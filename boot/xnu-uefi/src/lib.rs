//! Pure, testable pieces of the XNU loader: Mach-O parsing, the `boot_args` block, the device
//! tree, and memory-map arithmetic. No UEFI calls here, so `cargo test --lib` runs on any host.
#![cfg_attr(not(test), no_std)]

pub mod bootargs;
pub mod devtree;
pub mod macho;
pub mod memmap;
