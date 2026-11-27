//! Linux framebuffer (/dev/fb0) helpers. Geometry comes from sysfs, so no ioctls are needed.
use seed::Canvas;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FbInfo {
    pub w: u32,
    pub h: u32,
    pub bpp: u32,
    pub stride: u32, // bytes per scanline
}

fn read_num(p: &Path) -> io::Result<u32> {
    fs::read_to_string(p)?.trim().parse().map_err(|_| io::Error::new(io::ErrorKind::InvalidData, format!("bad number in {}", p.display())))
}

/// Read geometry from `/sys/class/graphics/fbN`.
pub fn read_info(dir: &Path) -> io::Result<FbInfo> {
    let vs = fs::read_to_string(dir.join("virtual_size"))?;
    let (w, h) = vs.trim().split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad virtual_size"))?;
    let bpp = read_num(&dir.join("bits_per_pixel"))?;
    let stride = read_num(&dir.join("stride")).unwrap_or(w * bpp / 8);
    Ok(FbInfo { w, h, bpp, stride })
}

/// Convert a canvas to the framebuffer's pixel layout (little-endian XRGB8888, RGB565 or BGR888).
pub fn encode(c: &Canvas, info: &FbInfo) -> Vec<u8> {
    let mut out = vec![0u8; (info.stride * info.h) as usize];
    let (w, h) = (info.w.min(c.w), info.h.min(c.h));
    for y in 0..h {
        for x in 0..w {
            let i = ((y * c.w + x) * 4) as usize;
            let (r, g, b) = (c.px[i], c.px[i + 1], c.px[i + 2]);
            let o = (y * info.stride + x * info.bpp / 8) as usize;
            match info.bpp {
                32 => out[o..o + 4].copy_from_slice(&[b, g, r, 0xFF]),
                24 => out[o..o + 3].copy_from_slice(&[b, g, r]),
                16 => {
                    let v = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
                    out[o..o + 2].copy_from_slice(&v.to_le_bytes());
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use seed::Color;

    fn canvas() -> Canvas {
        let mut c = Canvas::new(2, 2);
        c.put(0, 0, Color::rgb(0x11, 0x22, 0x33));
        c.put(1, 1, Color::rgb(0xFF, 0x00, 0x00));
        c
    }

    #[test]
    fn xrgb8888_is_bgrx_in_memory_with_stride_padding() {
        let info = FbInfo { w: 2, h: 2, bpp: 32, stride: 12 };
        let b = encode(&canvas(), &info);
        assert_eq!(b.len(), 24);
        assert_eq!(&b[0..4], &[0x33, 0x22, 0x11, 0xFF]);
        assert_eq!(&b[8..12], &[0, 0, 0, 0]); // padding stays zero
        assert_eq!(&b[16..20], &[0x00, 0x00, 0xFF, 0xFF]); // row 1, x=1
    }

    #[test]
    fn rgb565_and_bgr888() {
        let b = encode(&canvas(), &FbInfo { w: 2, h: 2, bpp: 16, stride: 4 });
        assert_eq!(u16::from_le_bytes([b[6], b[7]]), 0xF800); // pure red
        let b = encode(&canvas(), &FbInfo { w: 2, h: 2, bpp: 24, stride: 6 });
        assert_eq!(&b[0..3], &[0x33, 0x22, 0x11]);
    }

    #[test]
    fn smaller_canvas_does_not_overflow() {
        let b = encode(&canvas(), &FbInfo { w: 4, h: 4, bpp: 32, stride: 16 });
        assert_eq!(b.len(), 64);
        let b = encode(&Canvas::new(8, 8), &FbInfo { w: 2, h: 2, bpp: 32, stride: 8 });
        assert_eq!(b.len(), 16);
    }

    #[test]
    fn reads_sysfs_layout() {
        let d = std::env::temp_dir().join(format!("fb-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("virtual_size"), "1280,800\n").unwrap();
        fs::write(d.join("bits_per_pixel"), "32\n").unwrap();
        fs::write(d.join("stride"), "5120\n").unwrap();
        assert_eq!(read_info(&d).unwrap(), FbInfo { w: 1280, h: 800, bpp: 32, stride: 5120 });
        fs::remove_file(d.join("stride")).unwrap();
        assert_eq!(read_info(&d).unwrap().stride, 5120); // falls back to w*bpp/8
        fs::write(d.join("virtual_size"), "garbage").unwrap();
        assert!(read_info(&d).is_err());
        let _ = fs::remove_dir_all(d);
    }
}
