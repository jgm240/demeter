//! The 4096-byte `boot_args` block XNU reads at entry. Offsets were generated from Apple's own
//! `pexpert/i386/boot.h` (see tools/bootargs_layout.c) so they cannot drift from the kernel.

pub const SIZE: usize = 4096;
pub const COMMAND_LINE_LEN: usize = 1024;

const REVISION: usize = 0;
const VERSION: usize = 2;
const EFI_MODE: usize = 4;
const DEBUG_MODE: usize = 5;
const FLAGS: usize = 6;
const COMMAND_LINE: usize = 8;
const MEMORY_MAP: usize = 1032;
const MEMORY_MAP_SIZE: usize = 1036;
const MEMORY_MAP_DESC_SIZE: usize = 1040;
const MEMORY_MAP_DESC_VERSION: usize = 1044;
const DEVICE_TREE_P: usize = 1072;
const DEVICE_TREE_LENGTH: usize = 1076;
const KADDR: usize = 1080;
const KSIZE: usize = 1084;
const EFI_SYSTEM_TABLE: usize = 1104;
const KSLIDE: usize = 1108;
const PHYSICAL_MEMORY_SIZE: usize = 1144;
const FSB_FREQUENCY: usize = 1152;
const VIDEO: usize = 1192;
// Boot_Video fields (relative to VIDEO)
const V_DISPLAY: usize = 0;
const V_ROW_BYTES: usize = 4;
const V_WIDTH: usize = 8;
const V_HEIGHT: usize = 12;
const V_DEPTH: usize = 16;
const V_BASE_ADDR: usize = 48;

pub const BOOT_ARGS_VERSION: u16 = 2;
pub const BOOT_ARGS_REVISION: u16 = 0;
pub const EFI_MODE_64: u8 = 64;
pub const GRAPHICS_MODE: u32 = 1;

pub struct BootArgs {
    pub buf: [u8; SIZE],
}

impl Default for BootArgs {
    fn default() -> Self {
        Self::new()
    }
}

impl BootArgs {
    pub fn new() -> Self {
        let mut b = BootArgs { buf: [0; SIZE] };
        b.u16(REVISION, BOOT_ARGS_REVISION);
        b.u16(VERSION, BOOT_ARGS_VERSION);
        b.buf[EFI_MODE] = EFI_MODE_64;
        b
    }
    fn u16(&mut self, o: usize, v: u16) {
        self.buf[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, o: usize, v: u32) {
        self.buf[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, o: usize, v: u64) {
        self.buf[o..o + 8].copy_from_slice(&v.to_le_bytes());
    }
    /// ASCII only; anything longer than 1023 bytes is cut so a NUL always terminates it.
    pub fn set_command_line(&mut self, s: &str) {
        let field = &mut self.buf[COMMAND_LINE..COMMAND_LINE + COMMAND_LINE_LEN];
        field.fill(0);
        let n = s.len().min(COMMAND_LINE_LEN - 1);
        field[..n].copy_from_slice(&s.as_bytes()[..n]);
    }
    pub fn set_debug_mode(&mut self, v: u8) {
        self.buf[DEBUG_MODE] = v;
    }
    pub fn set_flags(&mut self, v: u16) {
        self.u16(FLAGS, v);
    }
    pub fn set_memory_map(&mut self, phys: u32, size: u32, desc_size: u32, desc_version: u32) {
        self.u32(MEMORY_MAP, phys);
        self.u32(MEMORY_MAP_SIZE, size);
        self.u32(MEMORY_MAP_DESC_SIZE, desc_size);
        self.u32(MEMORY_MAP_DESC_VERSION, desc_version);
    }
    pub fn set_device_tree(&mut self, phys: u32, len: u32) {
        self.u32(DEVICE_TREE_P, phys);
        self.u32(DEVICE_TREE_LENGTH, len);
    }
    pub fn set_kernel(&mut self, kaddr: u32, ksize: u32) {
        self.u32(KADDR, kaddr);
        self.u32(KSIZE, ksize);
    }
    pub fn set_efi_system_table(&mut self, phys: u32) {
        self.u32(EFI_SYSTEM_TABLE, phys);
    }
    pub fn set_kslide(&mut self, v: u32) {
        self.u32(KSLIDE, v);
    }
    pub fn set_physical_memory_size(&mut self, bytes: u64) {
        self.u64(PHYSICAL_MEMORY_SIZE, bytes);
    }
    pub fn set_fsb_frequency(&mut self, hz: u64) {
        self.u64(FSB_FREQUENCY, hz);
    }
    pub fn set_video(&mut self, base: u64, row_bytes: u32, width: u32, height: u32, depth: u32) {
        self.u32(VIDEO + V_DISPLAY, GRAPHICS_MODE);
        self.u32(VIDEO + V_ROW_BYTES, row_bytes);
        self.u32(VIDEO + V_WIDTH, width);
        self.u32(VIDEO + V_HEIGHT, height);
        self.u32(VIDEO + V_DEPTH, depth);
        self.u64(VIDEO + V_BASE_ADDR, base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rd32(b: &BootArgs, o: usize) -> u32 {
        u32::from_le_bytes(b.buf[o..o + 4].try_into().unwrap())
    }
    fn rd64(b: &BootArgs, o: usize) -> u64 {
        u64::from_le_bytes(b.buf[o..o + 8].try_into().unwrap())
    }

    #[test]
    fn defaults_identify_the_structure_version() {
        let b = BootArgs::new();
        assert_eq!(b.buf.len(), 4096);
        assert_eq!(u16::from_le_bytes([b.buf[0], b.buf[1]]), 0);
        assert_eq!(u16::from_le_bytes([b.buf[2], b.buf[3]]), 2);
        assert_eq!(b.buf[4], 64);
    }

    #[test]
    fn offsets_match_the_real_header() {
        // Values printed by tools/bootargs_layout.c compiled against xnu-12377.121.6's boot.h.
        let mut b = BootArgs::new();
        b.set_memory_map(0x1111, 0x2222, 48, 1);
        b.set_device_tree(0x3333, 0x4444);
        b.set_kernel(0x5555, 0x6666);
        b.set_efi_system_table(0x7777);
        b.set_kslide(0x8888);
        b.set_physical_memory_size(0x9999_0000_0000);
        b.set_fsb_frequency(0xAAAA);
        b.set_video(0xBBBB_0000_0000, 7680, 1920, 1080, 32);
        assert_eq!(rd32(&b, 1032), 0x1111);
        assert_eq!(rd32(&b, 1036), 0x2222);
        assert_eq!(rd32(&b, 1040), 48);
        assert_eq!(rd32(&b, 1044), 1);
        assert_eq!(rd32(&b, 1072), 0x3333);
        assert_eq!(rd32(&b, 1076), 0x4444);
        assert_eq!(rd32(&b, 1080), 0x5555);
        assert_eq!(rd32(&b, 1084), 0x6666);
        assert_eq!(rd32(&b, 1104), 0x7777);
        assert_eq!(rd32(&b, 1108), 0x8888);
        assert_eq!(rd64(&b, 1144), 0x9999_0000_0000);
        assert_eq!(rd64(&b, 1152), 0xAAAA);
        assert_eq!(rd32(&b, 1192), 1, "v_display = graphics");
        assert_eq!(rd32(&b, 1192 + 4), 7680);
        assert_eq!(rd32(&b, 1192 + 8), 1920);
        assert_eq!(rd32(&b, 1192 + 12), 1080);
        assert_eq!(rd32(&b, 1192 + 16), 32);
        assert_eq!(rd64(&b, 1192 + 48), 0xBBBB_0000_0000);
    }

    #[test]
    fn command_line_is_nul_terminated_and_bounded() {
        let mut b = BootArgs::new();
        b.set_command_line("-v serial=3");
        assert_eq!(&b.buf[8..19], b"-v serial=3");
        assert_eq!(b.buf[19], 0);
        let long = "x".repeat(5000);
        b.set_command_line(&long);
        assert_eq!(b.buf[8 + 1023], 0, "always NUL-terminated");
        assert_eq!(b.buf[8 + 1022], b'x');
        assert_eq!(rd32(&b, 1032), 0, "the next field is untouched");
        b.set_command_line("");
        assert!(b.buf[8..8 + 1024].iter().all(|&c| c == 0), "setting a shorter line clears the old one");
    }
}
