//! A minimal flattened device tree in the format XNU's `pexpert` expects:
//! node = { u32 nProperties, u32 nChildren, props..., children... };
//! prop = { char name[32], u32 length, value padded to 4 bytes }.

pub const NAME_LEN: usize = 32;

#[derive(Debug, PartialEq)]
pub enum DtError {
    BufferFull,
    NameTooLong,
}

pub struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Writer { buf, pos: 0 }
    }
    pub fn len(&self) -> usize {
        self.pos
    }
    pub fn is_empty(&self) -> bool {
        self.pos == 0
    }
    fn put(&mut self, bytes: &[u8]) -> Result<(), DtError> {
        let end = self.pos.checked_add(bytes.len()).ok_or(DtError::BufferFull)?;
        self.buf.get_mut(self.pos..end).ok_or(DtError::BufferFull)?.copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }
    /// Start a node that will be followed by exactly `props` properties and `children` child nodes.
    pub fn node(&mut self, props: u32, children: u32) -> Result<(), DtError> {
        self.put(&props.to_le_bytes())?;
        self.put(&children.to_le_bytes())
    }
    pub fn prop(&mut self, name: &str, value: &[u8]) -> Result<(), DtError> {
        if name.len() >= NAME_LEN {
            return Err(DtError::NameTooLong);
        }
        let mut n = [0u8; NAME_LEN];
        n[..name.len()].copy_from_slice(name.as_bytes());
        self.put(&n)?;
        self.put(&(value.len() as u32).to_le_bytes())?;
        self.put(value)?;
        let pad = (4 - value.len() % 4) % 4;
        self.put(&[0u8; 3][..pad])
    }
    /// A NUL-terminated string property.
    pub fn string(&mut self, name: &str, value: &str) -> Result<(), DtError> {
        let mut v = [0u8; 128];
        let n = value.len().min(127);
        v[..n].copy_from_slice(&value.as_bytes()[..n]);
        self.prop(name, &v[..n + 1])
    }
}

/// The smallest tree that describes an EFI-booted PC: a root with a few identifying properties
/// and `efi`, `chosen` children. Returns the encoded length.
pub fn minimal_tree(out: &mut [u8], model: &str) -> Result<usize, DtError> {
    let mut w = Writer::new(out);
    w.node(4, 2)?; // root
    w.string("name", "/")?;
    w.string("compatible", "ACPI")?;
    w.string("model", model)?;
    w.string("device_type", "bridge")?;
    w.node(2, 0)?; // /efi
    w.string("name", "efi")?;
    w.string("firmware-abi", "EFI64")?;
    w.node(1, 0)?; // /chosen
    w.string("name", "chosen")?;
    Ok(w.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rd32(b: &[u8], o: usize) -> u32 {
        u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
    }

    /// Walk a node and return (name, number of nodes in the subtree, end offset).
    fn walk(b: &[u8], mut o: usize) -> (String, usize, usize) {
        let (np, nc) = (rd32(b, o) as usize, rd32(b, o + 4) as usize);
        o += 8;
        let mut name = String::new();
        for _ in 0..np {
            let pname = std::str::from_utf8(&b[o..o + 32]).unwrap().trim_end_matches('\0').to_string();
            let len = rd32(b, o + 32) as usize;
            if pname == "name" {
                name = std::str::from_utf8(&b[o + 36..o + 36 + len - 1]).unwrap().to_string();
            }
            assert_eq!(o % 4, 0, "properties are 4-byte aligned");
            o += 36 + len + (4 - len % 4) % 4;
        }
        let mut count = 1;
        for _ in 0..nc {
            let (_, c, e) = walk(b, o);
            count += c;
            o = e;
        }
        (name, count, o)
    }

    #[test]
    fn minimal_tree_is_well_formed() {
        let mut buf = [0u8; 4096];
        let n = minimal_tree(&mut buf, "cultivarOS QEMU").unwrap();
        assert_eq!(n % 4, 0);
        let (name, nodes, end) = walk(&buf[..n], 0);
        assert_eq!(name, "/");
        assert_eq!(nodes, 3, "root + efi + chosen");
        assert_eq!(end, n, "the walk consumes exactly the encoded bytes");
        let model = b"cultivarOS QEMU";
        assert!(buf[..n].windows(model.len()).any(|w| w == model));
    }

    #[test]
    fn values_are_padded_and_counted_correctly() {
        let mut buf = [0u8; 256];
        let mut w = Writer::new(&mut buf);
        w.prop("x", &[1, 2, 3]).unwrap();
        assert_eq!(w.len(), 32 + 4 + 4, "name + length + value padded 3 -> 4");
        w.prop("y", &[]).unwrap();
        assert_eq!(w.len(), 40 + 36);
        assert_eq!(rd32(&buf, 32), 3);
    }

    #[test]
    fn errors_instead_of_overflowing() {
        let mut tiny = [0u8; 40];
        assert_eq!(minimal_tree(&mut tiny, "m").err(), Some(DtError::BufferFull));
        let mut buf = [0u8; 256];
        let mut w = Writer::new(&mut buf);
        assert_eq!(w.prop(&"n".repeat(32), &[]).err(), Some(DtError::NameTooLong));
        assert!(w.prop(&"n".repeat(31), &[]).is_ok(), "31 characters is the maximum");
        let long = "z".repeat(1000);
        let mut big = [0u8; 4096];
        let n = minimal_tree(&mut big, &long).unwrap();
        assert!(n < 4096, "an over-long model string is truncated, not overflowed");
    }
}
