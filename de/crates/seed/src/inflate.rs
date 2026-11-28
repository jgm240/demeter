//! Inflate (RFC 1951), zlib (RFC 1950) and gzip (RFC 1952) decoding, plain std. Used by the
//! image viewer (PNG) and the archive tool (.tar.gz, .zip).

#[derive(Debug, PartialEq)]
pub struct InflateError(pub &'static str);

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    bit: u32,
    nb: u32,
}

impl<'a> Bits<'a> {
    fn need(&mut self, n: u32) -> Result<(), InflateError> {
        while self.nb < n {
            let b = *self.d.get(self.pos).ok_or(InflateError("unexpected end of data"))?;
            self.pos += 1;
            self.bit |= (b as u32) << self.nb;
            self.nb += 8;
        }
        Ok(())
    }
    fn get(&mut self, n: u32) -> Result<u32, InflateError> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.nb -= n;
        Ok(v)
    }
}

struct Huff {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huff {
    fn new(lengths: &[u8]) -> Huff {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Huff { counts, symbols }
    }
    fn decode(&self, b: &mut Bits) -> Result<u16, InflateError> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.get(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(InflateError("bad Huffman code"))
    }
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Decompress a raw DEFLATE stream. `max` bounds the output (protection against zip bombs).
pub fn inflate(data: &[u8], max: usize) -> Result<Vec<u8>, InflateError> {
    let mut b = Bits { d: data, pos: 0, bit: 0, nb: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.get(1)?;
        match b.get(2)? {
            0 => {
                b.bit = 0;
                b.nb = 0;
                let p = b.pos;
                let hdr = data.get(p..p + 4).ok_or(InflateError("truncated stored block"))?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
                if u16::from_le_bytes([hdr[2], hdr[3]]) != !(len as u16) {
                    return Err(InflateError("stored block length mismatch"));
                }
                let body = data.get(p + 4..p + 4 + len).ok_or(InflateError("truncated stored block"))?;
                if out.len() + len > max {
                    return Err(InflateError("output too large"));
                }
                out.extend_from_slice(body);
                b.pos = p + 4 + len;
            }
            t @ (1 | 2) => {
                let (lit, dist) = if t == 1 {
                    let mut l = [8u8; 288];
                    for x in l.iter_mut().take(256).skip(144) { *x = 9; }
                    for x in l.iter_mut().take(280).skip(256) { *x = 7; }
                    (Huff::new(&l), Huff::new(&[5u8; 30]))
                } else {
                    let (hlit, hdist, hclen) = (b.get(5)? as usize + 257, b.get(5)? as usize + 1, b.get(4)? as usize + 4);
                    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for &o in ORDER.iter().take(hclen) {
                        cl[o] = b.get(3)? as u8;
                    }
                    let ch = Huff::new(&cl);
                    let mut lens = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < hlit + hdist {
                        let s = ch.decode(&mut b)?;
                        let (val, rep) = match s {
                            0..=15 => (s as u8, 1),
                            16 => (*lens.get(i.wrapping_sub(1)).ok_or(InflateError("bad repeat"))?, 3 + b.get(2)? as usize),
                            17 => (0, 3 + b.get(3)? as usize),
                            _ => (0, 11 + b.get(7)? as usize),
                        };
                        if i + rep > lens.len() {
                            return Err(InflateError("too many code lengths"));
                        }
                        for _ in 0..rep {
                            lens[i] = val;
                            i += 1;
                        }
                    }
                    (Huff::new(&lens[..hlit]), Huff::new(&lens[hlit..]))
                };
                loop {
                    let s = lit.decode(&mut b)? as usize;
                    if s < 256 {
                        if out.len() >= max {
                            return Err(InflateError("output too large"));
                        }
                        out.push(s as u8);
                    } else if s == 256 {
                        break;
                    } else {
                        let s = s - 257;
                        if s >= 29 {
                            return Err(InflateError("bad length code"));
                        }
                        let len = LBASE[s] as usize + b.get(LEXT[s] as u32)? as usize;
                        let ds = dist.decode(&mut b)? as usize;
                        if ds >= 30 {
                            return Err(InflateError("bad distance code"));
                        }
                        let d = DBASE[ds] as usize + b.get(DEXT[ds] as u32)? as usize;
                        if d > out.len() {
                            return Err(InflateError("distance too far back"));
                        }
                        if out.len() + len > max {
                            return Err(InflateError("output too large"));
                        }
                        for _ in 0..len {
                            out.push(out[out.len() - d]);
                        }
                    }
                }
            }
            _ => return Err(InflateError("bad block type")),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

/// Decompress a zlib stream (2-byte header, Adler-32 trailer not checked).
pub fn zlib(data: &[u8], max: usize) -> Result<Vec<u8>, InflateError> {
    if data.len() < 2 || data[0] & 0x0f != 8 || (((data[0] as u16) << 8) | data[1] as u16) % 31 != 0 {
        return Err(InflateError("not a zlib stream"));
    }
    inflate(&data[2..], max)
}

/// Decompress a gzip file.
pub fn gunzip(data: &[u8], max: usize) -> Result<Vec<u8>, InflateError> {
    if data.len() < 18 || data[0] != 0x1f || data[1] != 0x8b || data[2] != 8 {
        return Err(InflateError("not a gzip file"));
    }
    let flags = data[3];
    let mut p = 10;
    if flags & 4 != 0 {
        let n = u16::from_le_bytes([*data.get(p).ok_or(InflateError("truncated header"))?, *data.get(p + 1).ok_or(InflateError("truncated header"))?]) as usize;
        p += 2 + n;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            while *data.get(p).ok_or(InflateError("truncated header"))? != 0 {
                p += 1;
            }
            p += 1;
        }
    }
    if flags & 2 != 0 {
        p += 2;
    }
    inflate(data.get(p..).ok_or(InflateError("truncated header"))?, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZLIB: &[u8] = &[120, 218, 115, 73, 205, 77, 45, 73, 45, 82, 200, 44, 86, 72, 84, 40, 206, 77, 204, 201, 81, 72, 43, 202, 76, 205, 75, 201, 169, 84, 72, 73, 45, 206, 46, 201, 47, 208, 83, 112, 25, 85, 52, 170, 104, 232, 42, 2, 0, 103, 255, 11, 164];
    const GZ: &[u8] = &[31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 115, 73, 205, 77, 45, 73, 45, 82, 200, 44, 86, 72, 84, 40, 206, 77, 204, 201, 81, 72, 43, 202, 76, 205, 75, 201, 169, 84, 72, 73, 45, 206, 46, 201, 47, 208, 83, 112, 25, 85, 52, 170, 104, 232, 42, 2, 0, 135, 102, 136, 250, 228, 2, 0, 0];

    fn expected() -> Vec<u8> {
        "Demeter is a small friendly desktop. ".repeat(20).into_bytes()
    }

    #[test]
    fn decodes_zlib_and_gzip_made_by_real_tools() {
        assert_eq!(zlib(ZLIB, 1 << 20).unwrap(), expected());
        assert_eq!(gunzip(GZ, 1 << 20).unwrap(), expected());
    }

    #[test]
    fn stored_blocks_and_errors() {
        let stored = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
        assert_eq!(inflate(&stored, 100).unwrap(), b"abc");
        assert!(inflate(&[0x01, 0x03, 0x00, 0x00, 0x00, 1, 2, 3], 100).is_err(), "bad length check");
        assert!(inflate(&[0x07], 100).is_err(), "bad block type");
        assert!(inflate(&[], 100).is_err());
        assert!(zlib(b"nope", 100).is_err());
        assert!(gunzip(b"not gzip at all, really not", 100).is_err());
    }

    #[test]
    fn output_limit_stops_zip_bombs() {
        assert!(zlib(ZLIB, 100).is_err());
        assert!(gunzip(GZ, 100).is_err());
    }

    #[test]
    fn truncated_input_is_an_error_not_a_panic() {
        for n in 0..ZLIB.len() {
            let _ = zlib(&ZLIB[..n], 1 << 20);
        }
    }
}
