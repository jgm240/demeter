//! `.app` bundle support: discovery, Info.plist reading (XML or binary), and launching.
//!
//! Two kinds of bundle:
//! * cultivarOS bundles carry a `CultivarBuiltin` key and are hosted in-process by cultivar.
//! * Any other `.app` bundle (one you pin with `--pin`) is launched as its own process by the host.
//!   Whether it can *run* depends on what it links against; cultivarOS does not provide it.
use seed::plist::{self, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    pub path: PathBuf,
    pub name: String,
    pub id: String,
    pub version: String,
    pub exe: Option<PathBuf>,
    pub builtin: Option<String>,
}

fn read_info(path: &Path) -> Option<Value> {
    let info = path.join("Contents/Info.plist");
    let bytes = fs::read(&info).ok()?;
    let xml = if plist::is_binary(&bytes) {
        // Darwin ships `plutil`; convert binary plists to XML for our parser.
        let out = Command::new("plutil").args(["-convert", "xml1", "-o", "-"]).arg(&info).output().ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8(out.stdout).ok()?
    } else {
        String::from_utf8(bytes).ok()?
    };
    plist::parse(&xml).ok()
}

/// Read one bundle; `None` if it isn't a `.app` directory with a readable Info.plist.
pub fn load(path: &Path) -> Option<Bundle> {
    if path.extension()?.to_str()? != "app" || !path.is_dir() {
        return None;
    }
    let info = read_info(path)?;
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let name = info.str_of("CFBundleDisplayName").or_else(|| info.str_of("CFBundleName")).unwrap_or(stem);
    let exe = info
        .str_of("CFBundleExecutable")
        .map(|e| path.join("Contents/MacOS").join(e))
        .filter(|p| p.exists());
    Some(Bundle {
        path: path.to_path_buf(),
        name,
        id: info.str_of("CFBundleIdentifier").unwrap_or_default(),
        version: info.str_of("CFBundleShortVersionString").unwrap_or_default(),
        exe,
        builtin: info.str_of("CultivarBuiltin"),
    })
}

/// All bundles directly inside `dir`, sorted by name (case-insensitive).
pub fn discover(dir: &Path) -> Vec<Bundle> {
    let mut v: Vec<Bundle> = fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| load(&e.path())).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

/// Dock order: cultivarOS's own apps first, then external bundles; each group keeps its order.
pub fn dock_order(mut v: Vec<Bundle>) -> Vec<Bundle> {
    v.sort_by_key(|b| b.builtin.is_none()); // stable
    v
}

/// The command that launches an external bundle. Uses `open` where it exists (so LaunchServices
/// sets the app up properly), else executes the bundle's binary directly.
pub fn launch_command(b: &Bundle) -> Result<Command, String> {
    if b.builtin.is_some() {
        return Err(format!("{} is a built-in cultivarOS app; cultivar hosts it", b.name));
    }
    let open = Path::new("/usr/bin/open");
    if open.exists() {
        let mut c = Command::new(open);
        c.arg(&b.path);
        return Ok(c);
    }
    match &b.exe {
        Some(exe) => Ok(Command::new(exe)),
        None => Err(format!("{} has no executable", b.name)),
    }
}

pub fn launch_external(b: &Bundle) -> Result<std::process::Child, String> {
    launch_command(b)?.spawn().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn make(root: &Path, dir: &str, plist: &str, exe: Option<&str>) {
        let c = root.join(dir).join("Contents");
        fs::create_dir_all(c.join("MacOS")).unwrap();
        fs::write(c.join("Info.plist"), plist).unwrap();
        if let Some(e) = exe {
            fs::write(c.join("MacOS").join(e), "#!/bin/sh\n").unwrap();
        }
    }
    fn xml(body: &str) -> String {
        format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>{}</dict></plist>", body)
    }
    #[test]
    fn discovers_builtin_and_external() {
        let d = std::env::temp_dir().join(format!("bundles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        make(&d, "Zed.app", &xml("<key>CFBundleName</key><string>Zed</string><key>CFBundleIdentifier</key><string>org.z</string><key>CFBundleExecutable</key><string>zed</string>"), Some("zed"));
        make(&d, "Calc.app", &xml("<key>CFBundleName</key><string>Calc</string><key>CFBundleIdentifier</key><string>org.cultivaros.calc</string><key>CultivarBuiltin</key><string>calc</string>"), None);
        make(&d, "Broken.app", "not a plist", None);
        fs::create_dir_all(d.join("notabundle")).unwrap();
        let found = discover(&d);
        assert_eq!(found.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Calc", "Zed"]);
        assert_eq!(found[0].builtin.as_deref(), Some("calc"));
        assert!(found[0].exe.is_none());
        assert!(found[1].exe.as_ref().unwrap().ends_with("Contents/MacOS/zed"));
        assert!(launch_command(&found[0]).is_err()); // builtins are hosted, not spawned
        assert!(launch_command(&found[1]).is_ok());
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn dock_order_puts_builtins_first_and_is_stable() {
        let b = |n: &str, bi: Option<&str>| Bundle { path: n.into(), name: n.into(), id: n.into(), version: String::new(), exe: None, builtin: bi.map(String::from) };
        let v = dock_order(vec![b("X", None), b("A", Some("a")), b("Y", None), b("B", Some("b"))]);
        assert_eq!(v.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["A", "B", "X", "Y"]);
    }
    #[test]
    fn missing_executable_is_dropped_not_fatal() {
        let d = std::env::temp_dir().join(format!("bundles2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        make(&d, "Ghost.app", &xml("<key>CFBundleExecutable</key><string>nope</string>"), None);
        let b = load(&d.join("Ghost.app")).unwrap();
        assert_eq!(b.name, "Ghost"); // falls back to the folder name
        assert!(b.exe.is_none());
        let _ = fs::remove_dir_all(d);
    }
}
