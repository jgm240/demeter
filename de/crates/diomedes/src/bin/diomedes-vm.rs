//! diomedes-vm: the guest-side program for the QEMU preview. Runs as PID 1 inside a tiny Linux
//! initramfs (mounts, loads kernel modules), then serves the diomedes desktop on /dev/fb0.
//! Not Darwin: this is a preview of the desktop and apps on Linux.
use diomedes::vm::{run, Config};

#[cfg(target_os = "linux")]
mod init {
    use std::ffi::CString;
    use std::fs::File;
    use std::os::raw::{c_char, c_int, c_long, c_ulong, c_void};
    use std::os::unix::io::AsRawFd;

    extern "C" {
        fn mount(src: *const c_char, target: *const c_char, fstype: *const c_char, flags: c_ulong, data: *const c_void) -> c_int;
        fn syscall(num: c_long, ...) -> c_long;
        fn reboot(cmd: c_int) -> c_int;
        fn sync();
    }
    const SYS_FINIT_MODULE: c_long = 273; // aarch64
    const POWER_OFF: c_int = 0x4321_FEDC;

    fn mount_fs(fstype: &str, target: &str) {
        let (s, t, f) = (CString::new(fstype).unwrap(), CString::new(target).unwrap(), CString::new(fstype).unwrap());
        if unsafe { mount(s.as_ptr(), t.as_ptr(), f.as_ptr(), 0, std::ptr::null()) } != 0 {
            eprintln!("diomedes-init: mount {} on {}: {}", fstype, target, std::io::Error::last_os_error());
        }
    }

    /// Load the modules listed (in dependency order) in /modules.list.
    fn load_modules(list: &str) {
        let Ok(text) = std::fs::read_to_string(list) else { return };
        for path in text.lines().filter(|l| !l.is_empty()) {
            match File::open(path) {
                Ok(f) => {
                    let empty = CString::new("").unwrap();
                    let r = unsafe { syscall(SYS_FINIT_MODULE, f.as_raw_fd() as c_long, empty.as_ptr(), 0 as c_long) };
                    let err = std::io::Error::last_os_error();
                    if r != 0 && err.raw_os_error() != Some(17) {
                        eprintln!("diomedes-init: {}: {}", path, err); // 17 = EEXIST (already loaded)
                    } else {
                        eprintln!("diomedes-init: loaded {}", path);
                    }
                }
                Err(e) => eprintln!("diomedes-init: {}: {}", path, e),
            }
        }
    }

    pub fn setup() {
        mount_fs("proc", "/proc");
        mount_fs("sysfs", "/sys");
        mount_fs("devtmpfs", "/dev");
        load_modules("/modules.list");
    }

    pub fn poweroff() -> ! {
        unsafe {
            sync();
            reboot(POWER_OFF);
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }
}

#[cfg(target_os = "linux")]
fn main() {
    let is_init = std::process::id() == 1;
    if is_init {
        init::setup();
    }
    let result = run(&Config::default());
    eprintln!("diomedes-vm: exited: {:?}", result);
    if is_init {
        init::poweroff();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    let _ = (run, Config::default);
    eprintln!("diomedes-vm runs inside the Linux guest; build it with --target aarch64-unknown-linux-musl (see docs/VM.md)");
    std::process::exit(2);
}
