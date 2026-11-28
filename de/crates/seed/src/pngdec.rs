//! PNG decoding (8-bit greyscale, RGB, palette, grey+alpha and RGBA; not interlaced).
use crate::canvas::Canvas;
use crate::inflate;

fn paeth(a: i32, b: i32, c: i32) -> i32 {
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
}

/// Decode a PNG file into a canvas. Errors are short messages for the user.
pub fn decode(data: &[u8]) -> Result<Canvas, String> {
    if data.len() < 8 || data[..8] != [0x89, b'P', b'N', b'G', 13, 10, 0x1a, 10] {
        return Err("not a PNG file".into());
    }
    let (mut p, mut ihdr, mut idat, mut plte) = (8usize, None, vec![], vec![]);
    let mut trns: Vec<u8> = vec![];
    while p + 8 <= data.len() {
        let len = u32::from_be_bytes([data[p], data[p + 1], data[p + 2], data[p + 3]]) as usize;
        let kind = &data[p + 4..p + 8];
        let body = data.get(p + 8..p + 8 + len).ok_or("truncated PNG")?;
        match kind {
            b"IHDR" if len >= 13 => ihdr = Some((u32::from_be_bytes([body[0], body[1], body[2], body[3]]), u32::from_be_bytes([body[4], body[5], body[6], body[7]]), body[8], body[9], body[12])),
            b"PLTE" => plte = body.to_vec(),
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + len;
    }
    let (w, h, depth, ctype, interlace) = ihdr.ok_or("missing PNG header")?;
    if depth != 8 {
        return Err(format!("{}-bit PNGs are not supported", depth));
    }
    if interlace != 0 {
        return Err("interlaced PNGs are not supported".into());
    }
    if w == 0 || h == 0 || w as u64 * h as u64 > 64_000_000 {
        return Err("image size is not supported".into());
    }
    let bpp = match ctype { 0 => 1, 2 => 3, 3 => 1, 4 => 2, 6 => 4, _ => return Err("unknown PNG colour type".into()) };
    let stride = w as usize * bpp;
    let raw = inflate::zlib(&idat, (stride + 1) * h as usize + 16).map_err(|e| e.0.to_string())?;
    if raw.len() < (stride + 1) * h as usize {
        return Err("PNG data is too short".into());
    }
    let mut img = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let f = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= bpp { img[y * stride + x - bpp] as i32 } else { 0 };
            let b = if y > 0 { img[(y - 1) * stride + x] as i32 } else { 0 };
            let c = if x >= bpp && y > 0 { img[(y - 1) * stride + x - bpp] as i32 } else { 0 };
            let add = match f { 0 => 0, 1 => a, 2 => b, 3 => (a + b) / 2, 4 => paeth(a, b, c), _ => return Err("bad PNG filter".into()) };
            img[y * stride + x] = (line[x] as i32 + add) as u8;
        }
    }
    let mut c = Canvas::new(w, h);
    for i in 0..(w * h) as usize {
        let s = &img[i * bpp..i * bpp + bpp];
        let (r, g, b, a) = match ctype {
            0 => (s[0], s[0], s[0], 255),
            2 => (s[0], s[1], s[2], 255),
            3 => {
                let k = s[0] as usize;
                (*plte.get(k * 3).unwrap_or(&0), *plte.get(k * 3 + 1).unwrap_or(&0), *plte.get(k * 3 + 2).unwrap_or(&0), *trns.get(k).unwrap_or(&255))
            }
            4 => (s[0], s[0], s[0], s[1]),
            _ => (s[0], s[1], s[2], s[3]),
        };
        c.px[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, a]);
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 3, 8, 6, 0, 0, 0, 180, 244, 174, 198, 0, 0, 0, 36, 73, 68, 65, 84, 120, 156, 99, 96, 100, 98, 62, 193, 205, 195, 123, 73, 84, 76, 252, 142, 188, 130, 226, 51, 70, 6, 110, 49, 69, 85, 36, 192, 196, 128, 6, 0, 217, 249, 6, 42, 73, 238, 204, 95, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];

    #[test]
    fn decodes_a_png_with_sub_and_up_filters_made_by_python() {
        let c = decode(REAL).unwrap();
        assert_eq!((c.w, c.h), (4, 3));
        let rows: Vec<Vec<u8>> = vec![vec![1, 2, 3, 200, 11, 12, 13, 210, 21, 22, 23, 220, 31, 32, 33, 230], vec![0, 11, 22, 33, 37, 48, 59, 70, 74, 85, 96, 107, 111, 122, 133, 144], vec![0, 11, 22, 33, 37, 48, 59, 70, 74, 85, 96, 107, 111, 122, 133, 144]];
        for y in 0..3 {
            for x in 0..4 {
                let want = &rows[y][x * 4..x * 4 + 4];
                let got = c.get(x as i32, y as i32).unwrap();
                assert_eq!([got.r, got.g, got.b, got.a], [want[0], want[1], want[2], want[3]], "pixel {},{}", x, y);
            }
        }
    }

    #[test]
    fn roundtrips_our_own_encoder() {
        let mut c = Canvas::new(7, 5);
        for i in 0..35 {
            c.put(i % 7, i / 7, crate::canvas::Color::rgb((i * 7) as u8, (i * 3) as u8, 200));
        }
        let back = decode(&c.to_png_rgba()).unwrap();
        assert_eq!(back.px, c.px);
        let rgb = decode(&c.to_png()).unwrap();
        assert_eq!((rgb.w, rgb.h), (7, 5));
        assert_eq!(rgb.get(3, 2).unwrap().b, 200);
    }

    #[test]
    fn bad_files_give_messages_not_panics() {
        assert!(decode(b"GIF89a").is_err());
        assert!(decode(&REAL[..30]).is_err());
        for n in 0..REAL.len() {
            let _ = decode(&REAL[..n]);
        }
    }
}
