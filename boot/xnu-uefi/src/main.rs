// Placeholder: the real UEFI entry point is written once the kernel image has been inspected.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[no_mangle]
pub extern "efiapi" fn efi_main(_image: *const core::ffi::c_void, _st: *const core::ffi::c_void) -> usize {
    0
}
