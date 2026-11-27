//! Helpers over the raw EFI memory map the kernel receives (an array of fixed-size descriptors).

pub const EFI_RESERVED: u32 = 0;
pub const EFI_LOADER_CODE: u32 = 1;
pub const EFI_LOADER_DATA: u32 = 2;
pub const EFI_BOOT_CODE: u32 = 3;
pub const EFI_BOOT_DATA: u32 = 4;
pub const EFI_RUNTIME_CODE: u32 = 5;
pub const EFI_RUNTIME_DATA: u32 = 6;
pub const EFI_CONVENTIONAL: u32 = 7;
pub const EFI_ACPI_RECLAIM: u32 = 9;
pub const EFI_ACPI_NVS: u32 = 10;
pub const EFI_MMIO: u32 = 11;
pub const PAGE: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Desc {
    pub kind: u32,
    pub start: u64,
    pub pages: u64,
}

impl Desc {
    pub fn end(&self) -> u64 {
        self.start + self.pages * PAGE
    }
}

/// Iterate descriptors; `desc_size` comes from the firmware and may exceed 40 (it is 48 on EDK2).
pub fn descriptors(map: &[u8], desc_size: usize) -> impl Iterator<Item = Desc> + '_ {
    let n = if desc_size >= 40 { map.len() / desc_size } else { 0 };
    (0..n).map(move |i| {
        let o = i * desc_size;
        Desc {
            kind: u32::from_le_bytes(map[o..o + 4].try_into().unwrap()),
            start: u64::from_le_bytes(map[o + 8..o + 16].try_into().unwrap()),
            pages: u64::from_le_bytes(map[o + 24..o + 32].try_into().unwrap()),
        }
    })
}

/// Types whose memory the OS may use (the kernel treats these as ordinary RAM).
pub fn is_ram(kind: u32) -> bool {
    matches!(kind, EFI_LOADER_CODE | EFI_LOADER_DATA | EFI_BOOT_CODE | EFI_BOOT_DATA | EFI_CONVENTIONAL)
}

/// Total installed RAM as the kernel will see it: all usable types plus ACPI and runtime areas.
pub fn total_ram(map: &[u8], desc_size: usize) -> u64 {
    descriptors(map, desc_size)
        .filter(|d| is_ram(d.kind) || matches!(d.kind, EFI_RUNTIME_CODE | EFI_RUNTIME_DATA | EFI_ACPI_RECLAIM | EFI_ACPI_NVS))
        .map(|d| d.pages * PAGE)
        .sum()
}

/// First conventional-memory range at or above `min` that can hold `bytes`, aligned to `align`.
pub fn find_free(map: &[u8], desc_size: usize, min: u64, bytes: u64, align: u64) -> Option<u64> {
    descriptors(map, desc_size).filter(|d| d.kind == EFI_CONVENTIONAL).find_map(|d| {
        let start = d.start.max(min).next_multiple_of(align.max(1));
        (start + bytes <= d.end()).then_some(start)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(entries: &[(u32, u64, u64)], desc_size: usize) -> Vec<u8> {
        let mut m = vec![];
        for (k, s, p) in entries {
            let mut d = vec![0u8; desc_size];
            d[0..4].copy_from_slice(&k.to_le_bytes());
            d[8..16].copy_from_slice(&s.to_le_bytes());
            d[24..32].copy_from_slice(&p.to_le_bytes());
            m.extend(d);
        }
        m
    }

    #[test]
    fn iterates_with_any_descriptor_stride() {
        for stride in [40, 48, 64] {
            let m = map(&[(EFI_CONVENTIONAL, 0x10_0000, 256), (EFI_MMIO, 0xFEE0_0000, 1)], stride);
            let d: Vec<Desc> = descriptors(&m, stride).collect();
            assert_eq!(d.len(), 2, "stride {}", stride);
            assert_eq!(d[0], Desc { kind: EFI_CONVENTIONAL, start: 0x10_0000, pages: 256 });
            assert_eq!(d[0].end(), 0x20_0000);
        }
        assert_eq!(descriptors(&[0u8; 100], 0).count(), 0, "a zero stride is not an infinite loop");
        assert_eq!(descriptors(&[0u8; 100], 8).count(), 0, "a stride smaller than a descriptor is rejected");
    }

    #[test]
    fn total_ram_counts_only_memory_the_os_can_use() {
        let m = map(&[(EFI_CONVENTIONAL, 0x10_0000, 256), (EFI_BOOT_DATA, 0x20_0000, 16), (EFI_RUNTIME_DATA, 0x30_0000, 4), (EFI_MMIO, 0xFEE0_0000, 1000), (EFI_RESERVED, 0x1000, 8)], 48);
        assert_eq!(total_ram(&m, 48), (256 + 16 + 4) * 4096);
    }

    #[test]
    fn find_free_respects_minimum_size_and_alignment() {
        let m = map(&[(EFI_CONVENTIONAL, 0x10_0000, 16), (EFI_BOOT_DATA, 0x20_0000, 1000), (EFI_CONVENTIONAL, 0x100_0000, 4096)], 48);
        assert_eq!(find_free(&m, 48, 0, 0x8000, 0x1000), Some(0x10_0000));
        assert_eq!(find_free(&m, 48, 0x10_1000, 0x8000, 0x1000), Some(0x10_1000));
        assert_eq!(find_free(&m, 48, 0, 0x20_0000, 0x20_0000), Some(0x100_0000), "too big for the first hole");
        assert_eq!(find_free(&m, 48, 0x10_0001, 0x1000, 0x1_0000), Some(0x100_0000), "alignment pushes past the first hole");
        assert_eq!(find_free(&m, 48, 0, 1 << 40, 0x1000), None);
    }
}
