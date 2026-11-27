use cultivar::{brand, bundle, demo};
use std::path::{Path, PathBuf};
use std::process::exit;

const USAGE: &str = "\
cultivar - cultivarOS desktop environment (headless prototype)

USAGE:
  cultivar --demo <out-dir> [--apps <bundle-dir>]   render a scripted session to PNG frames
  cultivar --list <dir>...                          list .app bundles found in each directory
  cultivar --open <path.app>                        launch an external .app bundle
  cultivar --icons <out-dir>                        write icons (.iconset), logo, boot screen, preview sheet
  cultivar --wallpapers <out-dir> [WxH]             render every wallpaper (light and dark) plus a contact sheet
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--demo") => {
            let out = args.get(1).unwrap_or_else(|| usage());
            let apps = match args.iter().position(|a| a == "--apps") {
                Some(i) => PathBuf::from(args.get(i + 1).unwrap_or_else(|| usage())),
                None => PathBuf::from("../apps"),
            };
            match demo::run(&apps, Path::new(out)) {
                Ok(frames) => frames.iter().for_each(|f| println!("wrote {}", f.display())),
                Err(e) => {
                    eprintln!("demo failed: {}", e);
                    exit(1);
                }
            }
        }
        Some("--list") if args.len() > 1 => {
            for dir in &args[1..] {
                let found = bundle::discover(Path::new(dir));
                println!("{} ({} bundles)", dir, found.len());
                for b in found {
                    let kind = if b.builtin.is_some() { "cultivaros" } else if b.exe.is_some() { "external" } else { "no-exe" };
                    println!("  {:<28} {:<10} {:<8} {}", b.name, kind, b.version, b.id);
                }
            }
        }
        Some("--icons") => {
            let out = args.get(1).unwrap_or_else(|| usage());
            match brand::write_all(Path::new(out)) {
                Ok(files) => files.iter().for_each(|f| println!("wrote {}", f.display())),
                Err(e) => {
                    eprintln!("icons failed: {}", e);
                    exit(1);
                }
            }
        }
        Some("--wallpapers") => {
            let out = args.get(1).unwrap_or_else(|| usage());
            let (w, h) = args.get(2).and_then(|s| s.split_once('x')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).unwrap_or((1280, 800));
            match brand::write_wallpapers(Path::new(out), w, h) {
                Ok(files) => files.iter().for_each(|f| println!("wrote {}", f.display())),
                Err(e) => {
                    eprintln!("wallpapers failed: {}", e);
                    exit(1);
                }
            }
        }
        Some("--open") => {
            let p = args.get(1).unwrap_or_else(|| usage());
            match bundle::load(Path::new(p)).ok_or_else(|| "not a readable .app bundle".to_string()).and_then(|b| bundle::launch_external(&b)) {
                Ok(_) => println!("launched {}", p),
                Err(e) => {
                    eprintln!("cannot launch {}: {}", p, e);
                    exit(1);
                }
            }
        }
        _ => usage(),
    }
}

fn usage() -> ! {
    eprint!("{}", USAGE);
    exit(2)
}
