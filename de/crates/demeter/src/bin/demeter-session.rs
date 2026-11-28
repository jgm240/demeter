//! demeter-session: runs DemeterOS Shell on a real Debian system. It draws to the Linux
//! framebuffer (/dev/fb0) and reads /dev/input/event*, as the user who owns the session
//! (started by `demeter-session@<user>.service`).
//!
//! Environment: DEMETER_APPS (default /usr/share/demeter/apps), HOME (settings and files).
use demeter::vm::{run, Config};

#[cfg(target_os = "linux")]
fn main() {
    use std::path::PathBuf;
    let mut cfg = Config::default();
    cfg.apps_dir = std::env::var_os("DEMETER_APPS").map(PathBuf::from).unwrap_or_else(|| "/usr/share/demeter/apps".into());
    if let Some(h) = std::env::var_os("HOME") {
        cfg.home = h.into();
    }
    match run(&cfg) {
        Ok(exit) => {
            use demeter::vm::Exit;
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
            eprintln!("demeter-session: {}", e);
            std::process::exit(1);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    let _ = (run, Config::default);
    eprintln!("demeter-session runs on Linux. On a Mac, use tools/host/run.sh.");
    std::process::exit(2);
}
