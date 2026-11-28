//! Weather data from wttr.in (current conditions and a three day forecast), with an offline cache.
//! Shared by the Weather app and the desktop widget.
use crate::json::{self, Json};
use crate::net::{self, Fetcher};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub date: String,
    pub label: String,
    pub max_c: i32,
    pub min_c: i32,
    pub max_f: i32,
    pub min_f: i32,
    pub desc: String,
    /// Highest chance of rain during the day, percent.
    pub rain: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub place: String,
    pub desc: String,
    pub temp_c: i32,
    pub temp_f: i32,
    pub feels_c: i32,
    pub feels_f: i32,
    pub humidity: i32,
    pub wind_kmph: i32,
    pub wind_mph: i32,
    pub wind_dir: String,
    pub pressure: i32,
    pub uv: i32,
    pub visibility_km: i32,
    pub precip_mm: String,
    pub days: Vec<Day>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Sun,
    PartlyCloudy,
    Cloud,
    Rain,
    Storm,
    Snow,
    Fog,
}

/// The picture that goes with a wttr.in description such as "Light rain shower".
pub fn kind_of(desc: &str) -> Kind {
    let d = desc.to_ascii_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| d.contains(x));
    if has(&["thunder"]) {
        Kind::Storm
    } else if has(&["snow", "sleet", "blizzard", "ice pellet", "freezing"]) {
        Kind::Snow
    } else if has(&["rain", "drizzle", "shower"]) {
        Kind::Rain
    } else if has(&["fog", "mist", "haze", "smoke"]) {
        Kind::Fog
    } else if has(&["partly", "patchy cloud", "few cloud", "scattered"]) {
        Kind::PartlyCloudy
    } else if has(&["overcast", "cloud"]) {
        Kind::Cloud
    } else if has(&["sunny", "clear", "fair"]) {
        Kind::Sun
    } else {
        Kind::Cloud
    }
}

impl Weather {
    pub fn temp(&self, f: bool) -> i32 {
        if f { self.temp_f } else { self.temp_c }
    }
    pub fn feels(&self, f: bool) -> i32 {
        if f { self.feels_f } else { self.feels_c }
    }
    pub fn wind(&self, f: bool) -> String {
        if f { format!("{} mph {}", self.wind_mph, self.wind_dir) } else { format!("{} km/h {}", self.wind_kmph, self.wind_dir) }
    }
    pub fn kind(&self) -> Kind {
        kind_of(&self.desc)
    }
}

pub fn url(location: &str) -> String {
    format!("https://wttr.in/{}?format=j1", net::encode(location.trim()))
}

const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn weekday(date: &str) -> String {
    let p: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 {
        return date.to_string();
    }
    let d = crate::newsdata::days_from_civil(p[0], p[1], p[2]);
    DAYS[(d + 3).rem_euclid(7) as usize].to_string()
}

pub fn parse(body: &str) -> Option<Weather> {
    let j = json::parse(body)?;
    let cur = j.path("current_condition.0")?;
    let desc = cur.text("weatherDesc.0.value");
    if desc.is_empty() && cur.text("temp_C").is_empty() {
        return None;
    }
    let area = j.path("nearest_area.0");
    let place = area
        .map(|a| {
            let (n, c) = (a.text("areaName.0.value"), a.text("country.0.value"));
            if n.is_empty() { String::new() } else if c.is_empty() { n } else { format!("{}, {}", n, c) }
        })
        .unwrap_or_default();
    let days = j
        .get("weather")
        .map(Json::items)
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let hours = d.get("hourly").map(Json::items).unwrap_or(&[]);
            let noon = hours.get(4).or_else(|| hours.first());
            let date = d.text("date");
            Day {
                label: if i == 0 { "Today".into() } else { weekday(&date) },
                date,
                max_c: d.int("maxtempC").unwrap_or(0),
                min_c: d.int("mintempC").unwrap_or(0),
                max_f: d.int("maxtempF").unwrap_or(0),
                min_f: d.int("mintempF").unwrap_or(0),
                desc: noon.map(|h| h.text("weatherDesc.0.value")).unwrap_or_default(),
                rain: hours.iter().filter_map(|h| h.int("chanceofrain")).max().unwrap_or(0),
            }
        })
        .collect();
    Some(Weather {
        place,
        desc,
        temp_c: cur.int("temp_C").unwrap_or(0),
        temp_f: cur.int("temp_F").unwrap_or(0),
        feels_c: cur.int("FeelsLikeC").unwrap_or(0),
        feels_f: cur.int("FeelsLikeF").unwrap_or(0),
        humidity: cur.int("humidity").unwrap_or(0),
        wind_kmph: cur.int("windspeedKmph").unwrap_or(0),
        wind_mph: cur.int("windspeedMiles").unwrap_or(0),
        wind_dir: cur.text("winddir16Point"),
        pressure: cur.int("pressure").unwrap_or(0),
        uv: cur.int("uvIndex").unwrap_or(0),
        visibility_km: cur.int("visibility").unwrap_or(0),
        precip_mm: cur.text("precipMM"),
        days,
    })
}

/// Download and read the weather for `location` ("" lets wttr.in guess from the network address).
/// Returns the reading and the raw reply (for the cache).
pub fn fetch(fetcher: &dyn Fetcher, location: &str) -> Result<(Weather, String), String> {
    let body = fetcher.get(&url(location))?;
    parse(&body).map(|w| (w, body)).ok_or_else(|| "The weather service did not understand that place".to_string())
}

pub fn cache_path(home: &Path) -> PathBuf {
    home.join(".diomedes/cache/weather.json")
}

pub fn save_cache(home: &Path, body: &str, fetched: i64) {
    let p = cache_path(home);
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let _ = fs::write(p, format!("# {}\n{}", fetched, body));
}

pub fn load_cache(home: &Path) -> Option<(Weather, i64)> {
    let t = fs::read_to_string(cache_path(home)).ok()?;
    let (first, rest) = t.split_once('\n')?;
    let at = first.strip_prefix("# ")?.parse().ok()?;
    parse(rest).map(|w| (w, at))
}

/// The place the user chose in the Weather app ("" = guess from the network address).
pub fn location() -> String {
    seed::settings::get_or("weather_location", "")
}

pub fn fahrenheit() -> bool {
    seed::settings::get_bool("weather_f", false)
}

#[cfg(test)]
pub const SAMPLE: &str = r#"{"current_condition":[{"FeelsLikeC":"7","FeelsLikeF":"45","humidity":"81","precipMM":"0.2","pressure":"1009","temp_C":"9","temp_F":"48","uvIndex":"1","visibility":"10","weatherDesc":[{"value":"Light rain shower"}],"winddir16Point":"WSW","windspeedKmph":"19","windspeedMiles":"12"}],
"nearest_area":[{"areaName":[{"value":"London"}],"country":[{"value":"United Kingdom"}]}],
"weather":[
 {"date":"2026-11-28","maxtempC":"10","mintempC":"5","maxtempF":"50","mintempF":"41","hourly":[{"chanceofrain":"10","weatherDesc":[{"value":"Cloudy"}]},{"chanceofrain":"20","weatherDesc":[{"value":"Cloudy"}]},{"chanceofrain":"30","weatherDesc":[{"value":"Cloudy"}]},{"chanceofrain":"40","weatherDesc":[{"value":"Cloudy"}]},{"chanceofrain":"85","weatherDesc":[{"value":"Moderate rain"}]}]},
 {"date":"2026-11-29","maxtempC":"8","mintempC":"2","maxtempF":"46","mintempF":"36","hourly":[{"chanceofrain":"0","weatherDesc":[{"value":"Sunny"}]}]},
 {"date":"2026-11-30","maxtempC":"3","mintempC":"-2","maxtempF":"37","mintempF":"28","hourly":[{"chanceofrain":"0","weatherDesc":[{"value":"Light snow"}]}]}]}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Fake;

    #[test]
    fn reads_current_conditions_and_forecast() {
        let w = parse(SAMPLE).unwrap();
        assert_eq!(w.place, "London, United Kingdom");
        assert_eq!((w.temp_c, w.temp_f, w.feels_c, w.humidity), (9, 48, 7, 81));
        assert_eq!(w.wind(false), "19 km/h WSW");
        assert_eq!(w.wind(true), "12 mph WSW");
        assert_eq!(w.temp(true), 48);
        assert_eq!(w.days.len(), 3);
        assert_eq!(w.days[0].label, "Today");
        assert_eq!(w.days[1].label, "Sun"); // 29 Nov 2026 is a Sunday
        assert_eq!(w.days[2].label, "Mon");
        assert_eq!((w.days[2].min_c, w.days[2].max_f), (-2, 37));
        assert_eq!(w.days[0].rain, 85);
        assert_eq!(w.days[0].desc, "Moderate rain", "the forecast uses the midday reading");
        assert_eq!(w.kind(), Kind::Rain);
    }

    #[test]
    fn garbage_is_not_weather() {
        assert!(parse("").is_none());
        assert!(parse("Unknown location; please try ~51.5,-0.1").is_none());
        assert!(parse("{}").is_none());
        assert!(parse(r#"{"current_condition":[]}"#).is_none());
    }

    #[test]
    fn pictures_follow_the_description() {
        for (d, k) in [
            ("Sunny", Kind::Sun),
            ("Clear", Kind::Sun),
            ("Partly cloudy", Kind::PartlyCloudy),
            ("Overcast", Kind::Cloud),
            ("Light drizzle", Kind::Rain),
            ("Thundery outbreaks possible", Kind::Storm),
            ("Heavy snow", Kind::Snow),
            ("Patchy light rain with thunder", Kind::Storm),
            ("Mist", Kind::Fog),
            ("???", Kind::Cloud),
        ] {
            assert_eq!(kind_of(d), k, "{}", d);
        }
    }

    #[test]
    fn urls_fetching_and_the_cache() {
        assert_eq!(url("São Paulo"), "https://wttr.in/S%C3%A3o%20Paulo?format=j1");
        assert_eq!(url(""), "https://wttr.in/?format=j1");
        let fake = Fake(vec![(url("London"), Ok(SAMPLE.to_string())), (url("Nowhere"), Ok("Unknown location".into())), (url("Down"), Err("offline".into()))]);
        assert_eq!(fetch(&fake, "London").unwrap().0.temp_c, 9);
        assert!(fetch(&fake, "Nowhere").is_err());
        assert_eq!(fetch(&fake, "Down").unwrap_err(), "offline");
        let home = std::env::temp_dir().join(format!("wx-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        assert!(load_cache(&home).is_none());
        save_cache(&home, SAMPLE, 1234);
        let (w, at) = load_cache(&home).unwrap();
        assert_eq!((w.temp_c, at), (9, 1234));
        let _ = fs::remove_dir_all(&home);
    }
}
