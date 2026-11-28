//! diomedes-session: runs DiomedesOS Shell on a real Debian system. It draws to the Linux
//! framebuffer (/dev/fb0) and reads /dev/input/event*, as the user who owns the session
//! (started by `diomedes-session@<user>.service`).
//!
//! Environment: DIOMEDES_APPS (default /usr/share/diomedes/apps), HOME (settings and files).
use diomedes::vm::{run, Config};

#[cfg(target_os = "linux")]
fn main() {
    use std::path::PathBuf;
    let mut cfg = Config::default();
    cfg.apps_dir = std::env::var_os("DIOMEDES_APPS").map(PathBuf::from).unwrap_or_else(|| "/usr/share/diomedes/apps".into());
    if let Some(h) = std::env::var_os("HOME") {
        cfg.home = h.into();
    }
    match run(&cfg) {
        Ok(exit) => {
            use diomedes::vm::Exit;
            let cmd = match exit {
                Exit::Shutdown => Some("poweroff"),
                Exit::Restart => Some("reboot"),
                _ => None,
            };
            if let Some(c) = cmd {
                let _ = std::process::Command::new("systemctl").arg(c).status();
            }
        }
        Err(e) => {
            eprintln!("diomedes-session: {}", e);
            std::process::exit(1);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    let _ = (run, Config::default);
    eprintln!("diomedes-session runs on Linux. On a Mac, use tools/host/run.sh.");
    std::process::exit(2);
}
