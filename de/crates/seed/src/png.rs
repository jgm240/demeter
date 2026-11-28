//! Minimal PNG writer (RGB or RGBA, row filters and compressed deflate). No dependencies.

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for n in 0..256u32 {
        let mut c = n;
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        table[n as usize] = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &d in data {
        a = (a + d as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut tagged = kind.to_vec();
    tagged.extend_from_slice(body);
    out.extend_from_slice(&tagged);
    out.extend_from_slice(&crc32(&tagged).to_be_bytes());
}

/// Encode RGBA pixels as an RGB PNG (alpha is dropped).
pub fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    encode_with(w, h, rgba, false)
}

/// Encode RGBA pixels as an RGBA PNG.
pub fn encode_rgba(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    encode_with(w, h, rgba, true)
}


struct BitWriter {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl BitWriter {
    /// Write `n` bits, least significant first (the order DEFLATE packs fields).
    fn bits(&mut self, v: u32, n: u32) {
        self.acc |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Huffman codes are packed most significant bit first.
    fn code(&mut self, code: u32, len: u32) {
        let mut r = 0;
        for i in 0..len {
            r |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.bits(r, len);
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

fn fixed_literal(w: &mut BitWriter, sym: u32) {
    match sym {
        0..=143 => w.code(0x30 + sym, 8),
        144..=255 => w.code(0x190 + sym - 144, 9),
        256..=279 => w.code(sym - 256, 7),
        _ => w.code(0xC0 + sym - 280, 8),
    }
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Compress with LZ77 (hash chains) and the fixed Huffman code: smaller than stored blocks by a
/// wide margin on screenshots and logos, without needing a full dynamic-Huffman encoder.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 32768;
    const HASH: usize = 1 << 15;
    let mut w = BitWriter { out: Vec::with_capacity(data.len() / 4 + 16), acc: 0, n: 0 };
    w.bits(1, 1); // final block
    w.bits(1, 2); // fixed Huffman
    let (mut head, mut prev) = (vec![usize::MAX; HASH], vec![usize::MAX; data.len().max(1)]);
    let hash = |i: usize| ((data[i] as usize) << 10 ^ (data[i + 1] as usize) << 5 ^ data[i + 2] as usize) & (HASH - 1);
    let mut i = 0;
    while i < data.len() {
        let (mut best_len, mut best_dist) = (0usize, 0usize);
        if i + 2 < data.len() {
            let mut cand = head[hash(i)];
            let mut depth = 0;
            while cand != usize::MAX && i - cand <= WINDOW && depth < 24 {
                let max = (data.len() - i).min(258);
                let mut l = 0;
                while l < max && data[cand + l] == data[i + l] {
                    l += 1;
                }
                if l > best_len {
                    (best_len, best_dist) = (l, i - cand);
                    if l == max {
                        break;
                    }
                }
                cand = prev[cand];
                depth += 1;
            }
        }
        let step = if best_len >= 3 {
            let li = LBASE.iter().rposition(|&b| b as usize <= best_len).unwrap();
            fixed_literal(&mut w, 257 + li as u32);
            w.bits((best_len - LBASE[li] as usize) as u32, LEXT[li] as u32);
            let di = DBASE.iter().rposition(|&b| b as usize <= best_dist).unwrap();
            w.code(di as u32, 5);
            w.bits((best_dist - DBASE[di] as usize) as u32, DEXT[di] as u32);
            best_len
        } else {
            fixed_literal(&mut w, data[i] as u32);
            1
        };
        for k in i..i + step {
            if k + 2 < data.len() {
                let h = hash(k);
                prev[k] = head[h];
                head[h] = k;
            }
        }
        i += step;
    }
    fixed_literal(&mut w, 256);
    w.finish()
}

/// Choose, per row, the filter (none, sub or up) whose output has the smallest sum of magnitudes.
fn filter_row(row: &[u8], prev: &[u8], bpp: usize, out: &mut Vec<u8>) {
    let cost = |f: &[u8]| f.iter().map(|b| (*b as i8).unsigned_abs() as u32).sum::<u32>();
    let sub: Vec<u8> = (0..row.len()).map(|i| row[i].wrapping_sub(if i >= bpp { row[i - bpp] } else { 0 })).collect();
    let up: Vec<u8> = (0..row.len()).map(|i| row[i].wrapping_sub(prev[i])).collect();
    let (cn, cs, cu) = (cost(row), cost(&sub), cost(&up));
    if cs <= cn && cs <= cu {
        out.push(1);
        out.extend_from_slice(&sub);
    } else if cu < cn {
        out.push(2);
        out.extend_from_slice(&up);
    } else {
        out.push(0);
        out.extend_from_slice(row);
    }
}

fn encode_with(w: u32, h: u32, rgba: &[u8], alpha: bool) -> Vec<u8> {
    let bpp = if alpha { 4 } else { 3 };
    let stride = (w * bpp) as usize;
    let mut plain = Vec::with_capacity(h as usize * stride);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            plain.extend_from_slice(&rgba[i..i + bpp as usize]);
        }
    }
    let mut filtered = Vec::with_capacity(plain.len() + h as usize);
    let zero = vec![0u8; stride];
    for y in 0..h as usize {
        let row = &plain[y * stride..(y + 1) * stride];
        let prev = if y == 0 { &zero[..] } else { &plain[(y - 1) * stride..y * stride] };
        filter_row(row, prev, bpp as usize, &mut filtered);
    }
    let raw = filtered;
    let mut z = vec![0x78, 0x5e];
    z.extend_from_slice(&deflate(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, if alpha { 6 } else { 2 }, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deflate_roundtrips_and_shrinks_repetitive_data() {
        use crate::inflate::inflate;
        let mut data = vec![];
        for i in 0..20000u32 {
            data.push(((i / 7) % 13) as u8);
        }
        let mut noisy = vec![];
        let mut x = 12345u32;
        for _ in 0..5000 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            noisy.push((x >> 24) as u8);
        }
        for d in [&data[..], &noisy[..], b"", b"a", b"abcabcabcabcabcabcabcabcabc", &[7u8; 100_000][..]] {
            let z = deflate(d);
            assert_eq!(inflate(&z, 1 << 20).unwrap(), d, "roundtrip of {} bytes", d.len());
        }
        assert!(deflate(&data).len() < data.len() / 10);
        assert!(deflate(&[7u8; 100_000]).len() < 1000);
    }

    #[test]
    fn encoded_images_decode_back_and_are_small() {
        let mut c = crate::canvas::Canvas::new(200, 120);
        c.gradient_v(crate::canvas::Color::rgb(10, 80, 20), crate::canvas::Color::rgb(200, 220, 90));
        c.circle(100, 60, 40, crate::canvas::Color::rgb(255, 200, 0));
        let rgba = encode_rgba(200, 120, &c.px);
        assert!(rgba.len() < 200 * 120 * 4 / 4, "{} bytes", rgba.len());
        let back = crate::pngdec::decode(&rgba).unwrap();
        assert_eq!(back.px, c.px);
        let rgb = crate::pngdec::decode(&encode(200, 120, &c.px)).unwrap();
        assert_eq!(rgb.get(100, 60).unwrap().g, 200);
    }

    #[test]
    fn known_checksums() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
    #[test]
    fn rgba_header_has_colour_type_6() {
        let p = encode_rgba(1, 1, &[1, 2, 3, 4]);
        assert_eq!(p[25], 6); // IHDR colour type byte
        assert_eq!(encode(1, 1, &[1, 2, 3, 4])[25], 2);
    }
    #[test]
    fn signature_and_size() {
        let p = encode(2, 2, &[255; 16]);
        assert_eq!(&p[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&p[p.len() - 8..p.len() - 4], b"IEND");
    }
}
