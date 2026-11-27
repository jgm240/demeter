//! Writes cultivarOS's branding assets: per-app `.iconset` folders (for `iconutil`), the logo,
//! the boot screen, and a preview sheet.
use cultivar_apps::BUILTINS;
use seed::logo::{self, Scheme};
use seed::{icons, settings, wallpaper, Canvas, Color, Rect};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The ten PNGs an `.iconset` needs: (base size, scale).
pub const ICONSET_SIZES: [(u32, u32); 10] =
    [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)];

pub fn iconset_file(base: u32, scale: u32) -> String {
    if scale == 1 { format!("icon_{0}x{0}.png", base) } else { format!("icon_{0}x{0}@{1}x.png", base, scale) }
}

pub fn write_iconset(id: &str, dir: &Path, sizes: &[(u32, u32)]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let bad = || io::Error::new(io::ErrorKind::InvalidInput, format!("unknown app id: {}", id));
    for &(base, scale) in sizes {
        let icon = icons::app_icon(id, base * scale).ok_or_else(bad)?;
        fs::write(dir.join(iconset_file(base, scale)), icon.to_png_rgba())?;
    }
    Ok(())
}

pub fn write_all(out: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(out)?;
    let mut written = vec![];
    for id in BUILTINS {
        let dir = out.join(format!("{}.iconset", id));
        write_iconset(id, &dir, &ICONSET_SIZES)?;
        written.push(dir);
    }
    let dark_ink = (logo::INK, logo::GREEN_DEEP);
    let (black, white) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255));
    let colour = Scheme::Colour;
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("logo.png".into(), icons::logo(1024).to_png_rgba()),
        ("mark.png".into(), logo::mark(1024, colour).to_png_rgba()),
        ("mark-on-dark.png".into(), logo::mark(1024, Scheme::OnDark).to_png_rgba()),
        ("mark-black.png".into(), logo::mark(1024, Scheme::Mono(black)).to_png_rgba()),
        ("mark-white.png".into(), logo::mark(1024, Scheme::Mono(white)).to_png_rgba()),
        ("mark.svg".into(), logo::mark_svg().into_bytes()),
        ("app-icon.png".into(), logo::tile(1024).to_png_rgba()),
        ("wordmark.png".into(), logo::wordmark(240, dark_ink.0, dark_ink.1).to_png_rgba()),
        ("wordmark-black.png".into(), logo::wordmark(240, black, black).to_png_rgba()),
        ("wordmark-white.png".into(), logo::wordmark(240, white, white).to_png_rgba()),
        ("lockup-horizontal.png".into(), logo::lockup_horizontal(512, colour, dark_ink.0, dark_ink.1).to_png_rgba()),
        ("lockup-horizontal-black.png".into(), logo::lockup_horizontal(512, Scheme::Mono(black), black, black).to_png_rgba()),
        ("lockup-horizontal-white.png".into(), logo::lockup_horizontal(512, Scheme::Mono(white), white, white).to_png_rgba()),
        ("lockup-horizontal-on-dark.png".into(), logo::lockup_horizontal(512, Scheme::OnDark, logo::PAPER, logo::GREEN_LIGHT).to_png_rgba()),
        ("lockup-stacked.png".into(), logo::lockup_stacked(512, colour, dark_ink.0, dark_ink.1).to_png_rgba()),
        ("lockup-stacked-on-dark.png".into(), logo::boot_logo(512).to_png_rgba()),
        ("boot-logo.png".into(), logo::boot_logo(768).to_png_rgba()),
        ("boot-screen.png".into(), icons::boot_frame(1920, 1080, 0.6).to_png()),
        ("social-preview.png".into(), logo::social_preview().to_png()),
        ("logo-sheet.png".into(), logo::logo_sheet().to_png()),
        ("icon-sheet.png".into(), icons::icon_sheet(BUILTINS).to_png()),
    ];
    for size in [16u32, 32, 48, 64, 128, 180, 192, 256, 512] {
        files.push((format!("favicon-{}.png", size), logo::favicon(size).to_png_rgba()));
    }
    files.push((
        "favicon.ico".into(),
        logo::ico(&[16u32, 32, 48].map(|s| (s, logo::favicon(s).to_png_rgba()))),
    ));
    for (name, bytes) in files {
        fs::write(out.join(&name), bytes)?;
        written.push(out.join(&name));
    }
    Ok(written)
}

/// Render every wallpaper at `w` x `h` in light and dark mode (with the current accent) and a
/// contact sheet of all of them. Leaves the user's theme settings as they were.
pub fn write_wallpapers(out: &Path, w: u32, h: u32) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(out)?;
    let was_dark = settings::dark();
    let (cols, tw, th, pad) = (5u32, 300u32, 188u32, 16u32);
    let names = wallpaper::names();
    let mut sheet = Canvas::new(pad + cols * (tw + pad), pad + 2 * (th + pad + 22));
    sheet.fill(Color::rgb(24, 28, 40));
    let mut written = vec![];
    for (row, dark) in [false, true].into_iter().enumerate() {
        settings::set_dark(dark);
        for (i, n) in names.iter().enumerate() {
            let img = wallpaper::render(n, w, h);
            let path = out.join(format!("wallpaper-{}-{}.png", n, if dark { "dark" } else { "light" }));
            fs::write(&path, img.to_png())?;
            written.push(path);
            let mut t = img.scaled(tw, th);
            t.erase_outside_rrect(14);
            let (x, y) = ((pad + i as u32 * (tw + pad)) as i32, (pad + row as u32 * (th + pad + 22)) as i32);
            sheet.blit(&t, x, y);
            sheet.text(x + 4, y + th as i32 + 6, &format!("{} ({})", wallpaper::label(n), if dark { "dark" } else { "light" }), 2, Color::rgb(220, 226, 240));
        }
    }
    settings::set_dark(was_dark);
    let _ = Rect::new(0, 0, 0, 0);
    let sheet_path = out.join("wallpaper-sheet.png");
    fs::write(&sheet_path, sheet.to_png())?;
    written.push(sheet_path);
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iconset_names_match_apples_convention() {
        assert_eq!(iconset_file(16, 1), "icon_16x16.png");
        assert_eq!(iconset_file(512, 2), "icon_512x512@2x.png");
    }
    #[test]
    fn writes_rgba_pngs_and_rejects_unknown() {
        let d = std::env::temp_dir().join(format!("iconset-{}", std::process::id()));
        write_iconset("grove", &d, &[(16, 1), (16, 2)]).unwrap();
        let b = fs::read(d.join("icon_16x16@2x.png")).unwrap();
        assert_eq!(&b[..4], &[0x89, b'P', b'N', b'G']);
        assert_eq!(b[25], 6); // RGBA
        assert!(write_iconset("nope", &d, &[(16, 1)]).is_err());
        let _ = fs::remove_dir_all(d);
    }
}
