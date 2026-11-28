//! DiomedesOS's built-in apps. Each is a `seed::App`; `create` maps a bundle's
//! `DiomedesBuiltin` id to an instance.
use seed::App;
use std::path::Path;

pub mod about;
pub mod calc;
pub mod calendar;
pub mod capture;
pub mod clock;
pub mod disks;
pub mod gallery;
pub mod grove;
pub mod installer;
pub mod json;
pub mod kit;
pub mod lockpw;
pub mod logs;
pub mod net;
pub mod news;
pub mod newsdata;
pub mod nursery;
pub mod pack;
pub mod petal;
pub mod roots;
pub mod snake;
pub mod settings;
pub mod settings_more;
pub mod sprout;
pub mod stem;
pub mod stemtabs;
pub mod sweep;
pub mod syntax;
pub mod tasks;
pub mod timer;
pub mod weather;
pub mod weatherdata;
pub mod welcome;

pub const BUILTINS: &[&str] = &["grove", "sprout", "stem", "tasks", "petal", "calc", "clock", "settings", "about", "roots", "disks", "logs", "calendar", "timer", "welcome", "nursery", "gallery", "pack", "capture", "sweep", "snake", "installer", "news", "weather"];

const TEXT_EXTS: &[&str] = &[
    "txt", "md", "markdown", "rs", "toml", "json", "yaml", "yml", "py", "sh", "c", "h", "cpp", "swift", "js", "ts", "html", "css", "csv", "log",
    "ini", "cfg", "conf", "plist", "xml", "tex", "lock",
];

/// Pick the built-in app that should open `path`: (builtin id, app). `None` if no app handles it.
pub fn open_file(path: &Path, home: &Path) -> Option<(&'static str, Box<dyn App>)> {
    if !path.is_file() {
        return None;
    }
    if gallery::is_image(path) {
        return Some(("gallery", Box::new(gallery::Gallery::open(path))));
    }
    if pack::is_archive(path) {
        return Some(("pack", Box::new(pack::Pack::open(path))));
    }
    let texty = match path.extension().and_then(|e| e.to_str()) {
        Some(e) => TEXT_EXTS.contains(&e.to_ascii_lowercase().as_str()),
        None => true, // README, Makefile, ...
    };
    if texty {
        Some(("sprout", Box::new(sprout::Sprout::open(path, home.to_path_buf()))))
    } else {
        None
    }
}

/// `home` is the user's home directory: Grove and Stem start there, Tasks saves under it.
pub fn create(id: &str, home: &Path) -> Option<Box<dyn App>> {
    Some(match id {
        "grove" => Box::new(grove::Grove::new(home.to_path_buf())),
        "sprout" => Box::new(sprout::Sprout::new(home.to_path_buf())),
        "stem" => Box::new(stemtabs::StemTabs::new(home.to_path_buf())),
        "tasks" => Box::new(tasks::Tasks::new(Some(home.join(".diomedes/tasks.txt")))),
        "petal" => Box::new(petal::Petal::new()),
        "calc" => Box::new(calc::Calc::new()),
        "clock" => Box::new(clock::Clock::new()),
        "settings" => Box::new(settings::Settings::new()),
        "about" => Box::new(about::About::new(about::kernel_string())),
        "roots" => Box::new(roots::Roots::new()),
        "disks" => Box::new(disks::Disks::new()),
        "logs" => Box::new(logs::Logs::new()),
        "calendar" => Box::new(calendar::Calendar::new(Some(home.join(".diomedes/calendar.txt")))),
        "timer" => Box::new(timer::Timer::new()),
        "welcome" => Box::new(welcome::Welcome::new()),
        "nursery" => Box::new(nursery::Nursery::new()),
        "gallery" => Box::new(gallery::Gallery::new(home.to_path_buf())),
        "pack" => Box::new(pack::Pack::open(&home.join("(choose an archive in Grove)"))),
        "installer" => Box::new(installer::Installer::new()),
        "sweep" => Box::new(sweep::Sweep::new()),
        "news" => Box::new(news::News::new(home.to_path_buf())),
        "weather" => Box::new(weather::WeatherApp::new(home.to_path_buf())),
        "snake" => Box::new(snake::Snake::new()),
        "capture" => Box::new(capture::Capture::new(home.to_path_buf())),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn open_file_chooses_an_app_by_extension() {
        let d = std::env::temp_dir().join(format!("openfile-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (name, expect) in [("a.TXT", true), ("b.rs", true), ("README", true), ("song.mp3", false)] {
            std::fs::write(d.join(name), "hi").unwrap();
            let got = super::open_file(&d.join(name), &d);
            assert_eq!(got.is_some(), expect, "{}", name);
            if let Some((id, mut app)) = got {
                assert_eq!(id, "sprout");
                assert!(app.title().starts_with("Sprout"));
                let mut c = seed::Canvas::new(480, 340);
                app.draw(&mut c);
            }
        }
        std::fs::write(d.join("pic.png"), "not really a png").unwrap();
        std::fs::write(d.join("bundle.zip"), "PK").unwrap();
        assert_eq!(super::open_file(&d.join("pic.png"), &d).unwrap().0, "gallery");
        assert_eq!(super::open_file(&d.join("bundle.zip"), &d).unwrap().0, "pack");
        assert!(super::open_file(&d.join("missing.txt"), &d).is_none());
        assert!(super::open_file(&d, &d).is_none(), "folders are not files");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn every_builtin_creates_and_draws() {
        let home = std::env::temp_dir();
        for id in super::BUILTINS {
            let mut app = super::create(id, &home).unwrap_or_else(|| panic!("{} missing", id));
            let (w, h) = app.size();
            let mut c = seed::Canvas::new(w, h);
            app.draw(&mut c);
            assert!(!app.title().is_empty());
        }
        assert!(super::create("nope", &home).is_none());
    }
}
