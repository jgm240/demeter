//! Parse the XNU kernel's Mach-O file: where each segment goes in physical memory, and the
//! entry point. The kernel is linked high (KERNEL_BASE + physical) except the `__HIB` segment,
//! which is linked at its physical address because the kernel starts in 32-bit mode with paging off.

pub const KERNEL_BASE: u64 = 0xFFFF_FF80_0000_0000;
const MH_MAGIC_64: u32 = 0xFEED_FACF;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;
const LC_SEGMENT_64: u32 = 0x19;
const LC_UNIXTHREAD: u32 = 0x5;
const X86_THREAD_STATE64: u32 = 4;
const RIP_INDEX: usize = 16; // rax rbx rcx rdx rdi rsi rbp rsp r8-r15 rip ...
pub const MAX_SEGMENTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub name: [u8; 16],
    pub vmaddr: u64,
    pub vmsize: u64,
    pub fileoff: u64,
    pub filesize: u64,
}

impl Segment {
    pub fn name_str(&self) -> &str {
        let n = self.name.iter().position(|&b| b == 0).unwrap_or(16);
        core::str::from_utf8(&self.name[..n]).unwrap_or("?")
    }
    /// Physical load address.
    pub fn phys(&self) -> u64 {
        phys_of(self.vmaddr)
    }
}

pub fn phys_of(vm: u64) -> u64 {
    if vm >= KERNEL_BASE { vm - KERNEL_BASE } else { vm }
}

#[derive(Debug, PartialEq)]
pub enum MachoError {
    TooSmall,
    BadMagic,
    WrongCpu,
    Truncated,
    BadSegment,
    NoEntry,
    TooManySegments,
}

pub struct Kernel<'a> {
    pub data: &'a [u8],
    pub entry_vm: u64,
    segments: [Segment; MAX_SEGMENTS],
    count: usize,
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}
fn u64_at(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?))
}

pub fn parse(data: &[u8]) -> Result<Kernel<'_>, MachoError> {
    if data.len() < 32 {
        return Err(MachoError::TooSmall);
    }
    if u32_at(data, 0) != Some(MH_MAGIC_64) {
        return Err(MachoError::BadMagic);
    }
    if u32_at(data, 4) != Some(CPU_TYPE_X86_64) {
        return Err(MachoError::WrongCpu);
    }
    let ncmds = u32_at(data, 16).ok_or(MachoError::Truncated)?;
    let mut off = 32usize;
    let mut segments = [Segment { name: [0; 16], vmaddr: 0, vmsize: 0, fileoff: 0, filesize: 0 }; MAX_SEGMENTS];
    let (mut count, mut entry) = (0usize, None);
    for _ in 0..ncmds {
        let cmd = u32_at(data, off).ok_or(MachoError::Truncated)?;
        let size = u32_at(data, off + 4).ok_or(MachoError::Truncated)? as usize;
        if size < 8 || off.checked_add(size).map_or(true, |e| e > data.len()) {
            return Err(MachoError::Truncated);
        }
        match cmd {
            LC_SEGMENT_64 => {
                if size < 72 {
                    return Err(MachoError::BadSegment);
                }
                let mut name = [0u8; 16];
                name.copy_from_slice(&data[off + 8..off + 24]);
                let s = Segment {
                    name,
                    vmaddr: u64_at(data, off + 24).ok_or(MachoError::Truncated)?,
                    vmsize: u64_at(data, off + 32).ok_or(MachoError::Truncated)?,
                    fileoff: u64_at(data, off + 40).ok_or(MachoError::Truncated)?,
                    filesize: u64_at(data, off + 48).ok_or(MachoError::Truncated)?,
                };
                if s.filesize > s.vmsize || s.fileoff.checked_add(s.filesize).map_or(true, |e| e > data.len() as u64) {
                    return Err(MachoError::BadSegment);
                }
                if s.vmsize > 0 {
                    if count == MAX_SEGMENTS {
                        return Err(MachoError::TooManySegments);
                    }
                    segments[count] = s;
                    count += 1;
                }
            }
            LC_UNIXTHREAD => {
                // cmd, cmdsize, flavor, count, then the register file
                if u32_at(data, off + 8) == Some(X86_THREAD_STATE64) {
                    entry = u64_at(data, off + 16 + RIP_INDEX * 8);
                }
            }
            _ => {}
        }
        off += size;
    }
    Ok(Kernel { data, entry_vm: entry.ok_or(MachoError::NoEntry)?, segments, count })
}

impl<'a> Kernel<'a> {
    pub fn segments(&self) -> &[Segment] {
        &self.segments[..self.count]
    }
    pub fn entry_phys(&self) -> u64 {
        phys_of(self.entry_vm)
    }
    /// Lowest and one-past-highest physical address any segment occupies.
    pub fn phys_range(&self) -> (u64, u64) {
        let lo = self.segments().iter().map(|s| s.phys()).min().unwrap_or(0);
        let hi = self.segments().iter().map(|s| s.phys() + s.vmsize).max().unwrap_or(0);
        (lo, hi)
    }
    pub fn file_bytes(&self, s: &Segment) -> &'a [u8] {
        &self.data[s.fileoff as usize..(s.fileoff + s.filesize) as usize]
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a tiny Mach-O: one command list from (name, vmaddr, vmsize, fileoff, filesize) segments.
    pub fn fake(segs: &[(&str, u64, u64, u64, u64)], rip: Option<u64>, payload: usize) -> Vec<u8> {
        let mut cmds: Vec<u8> = vec![];
        for (n, vm, vs, fo, fs) in segs {
            let mut c = vec![];
            c.extend_from_slice(&LC_SEGMENT_64.to_le_bytes());
            c.extend_from_slice(&72u32.to_le_bytes());
            let mut name = [0u8; 16];
            name[..n.len()].copy_from_slice(n.as_bytes());
            c.extend_from_slice(&name);
            for v in [vm, vs, fo, fs] {
                c.extend_from_slice(&v.to_le_bytes());
            }
            c.resize(72, 0);
            cmds.extend(c);
        }
        let mut ncmds = segs.len() as u32;
        if let Some(rip) = rip {
            let mut c = vec![];
            c.extend_from_slice(&LC_UNIXTHREAD.to_le_bytes());
            c.extend_from_slice(&(16 + 42 * 8u32).to_le_bytes());
            c.extend_from_slice(&X86_THREAD_STATE64.to_le_bytes());
            c.extend_from_slice(&42u32.to_le_bytes());
            let mut regs = [0u64; 21];
            regs[RIP_INDEX] = rip;
            for r in regs {
                c.extend_from_slice(&r.to_le_bytes());
            }
            c.resize(16 + 42 * 8, 0);
            cmds.extend(c);
            ncmds += 1;
        }
        let mut f = vec![];
        for v in [MH_MAGIC_64, CPU_TYPE_X86_64, 3, 2, ncmds, cmds.len() as u32, 0, 0] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.extend(cmds);
        f.resize(f.len().max(0x1000) + payload, 0xAB);
        f
    }

    #[test]
    fn parses_segments_entry_and_physical_addresses() {
        let d = fake(&[("__HIB", 0x10_0000, 0x4000, 0x1000, 0x2000), ("__TEXT", KERNEL_BASE + 0x20_0000, 0x10_0000, 0x3000, 0x8000)], Some(0x10_0040), 0x20_000);
        let k = parse(&d).unwrap();
        assert_eq!(k.segments().len(), 2);
        assert_eq!(k.segments()[0].name_str(), "__HIB");
        assert_eq!(k.segments()[0].phys(), 0x10_0000, "low segments keep their address");
        assert_eq!(k.segments()[1].phys(), 0x20_0000, "high segments lose KERNEL_BASE");
        assert_eq!(k.entry_phys(), 0x10_0040);
        assert_eq!(k.phys_range(), (0x10_0000, 0x30_0000));
        assert_eq!(k.file_bytes(&k.segments()[0]).len(), 0x2000);
        assert_eq!(k.file_bytes(&k.segments()[0])[0], 0xAB);
    }

    #[test]
    fn high_entry_points_are_translated() {
        let d = fake(&[("__TEXT", KERNEL_BASE + 0x20_0000, 0x1000, 0x1000, 0x100)], Some(KERNEL_BASE + 0x20_1234), 0x1000);
        assert_eq!(parse(&d).unwrap().entry_phys(), 0x20_1234);
    }

    #[test]
    fn zero_size_segments_are_ignored() {
        let d = fake(&[("__PAGEZERO", 0, 0, 0, 0), ("__TEXT", 0x10_0000, 0x1000, 0x1000, 0x10)], Some(0x10_0000), 0x1000);
        assert_eq!(parse(&d).unwrap().segments().len(), 1);
    }

    #[test]
    fn rejects_bad_input_without_panicking() {
        assert_eq!(parse(&[]).err(), Some(MachoError::TooSmall));
        assert_eq!(parse(&[0u8; 64]).err(), Some(MachoError::BadMagic));
        let mut d = fake(&[("__TEXT", 0x10_0000, 0x1000, 0x1000, 0x10)], Some(0x10_0000), 0x1000);
        d[4] = 0x0C; // arm64
        assert_eq!(parse(&d).err(), Some(MachoError::WrongCpu));
        let d = fake(&[("__TEXT", 0x10_0000, 0x1000, 0x1000, 0x10)], None, 0x1000);
        assert_eq!(parse(&d).err(), Some(MachoError::NoEntry));
        let d = fake(&[("__TEXT", 0x10_0000, 0x10, 0x1000, 0x100)], Some(1), 0x1000); // filesize > vmsize
        assert_eq!(parse(&d).err(), Some(MachoError::BadSegment));
        let d = fake(&[("__TEXT", 0x10_0000, 0x1000_0000, 0x1000, 0x1000_0000)], Some(1), 0x1000); // file too short
        assert_eq!(parse(&d).err(), Some(MachoError::BadSegment));
        let mut d = fake(&[("__TEXT", 0x10_0000, 0x1000, 0x1000, 0x10)], Some(0x10_0000), 0x1000);
        d[16] = 200; // claims 200 load commands
        assert!(parse(&d).is_err());
        let many: Vec<(&str, u64, u64, u64, u64)> = (0..17).map(|i| ("S", 0x10_0000 + i * 0x1000, 0x1000, 0x1000, 0x10)).collect();
        assert_eq!(parse(&fake(&many, Some(1), 0x1000)).err(), Some(MachoError::TooManySegments));
    }

    #[test]
    fn truncated_file_is_an_error_not_a_panic() {
        let d = fake(&[("__TEXT", 0x10_0000, 0x1000, 0x1000, 0x10)], Some(0x10_0000), 0x1000);
        for cut in [10, 31, 40, 80, 120] {
            assert!(parse(&d[..cut]).is_err(), "cut at {}", cut);
        }
    }
}
