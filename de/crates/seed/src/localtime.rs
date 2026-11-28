//! The wall-clock time in the user's time zone, from the C library (works with glibc and musl;
//! on a system without a time zone database it is UTC).
use std::os::raw::{c_char, c_int, c_long};
use std::time::{SystemTime, UNIX_EPOCH};

#[repr(C)]
struct Tm {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: c_long,
    tm_zone: *const c_char,
}

extern "C" {
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub year: i32,
    pub month: u32, // 1..=12
    pub day: u32,   // 1..=31
    pub hour: u32,
    pub min: u32,
    pub sec: u32,
    pub weekday: u32, // 0 = Sunday
}

pub fn at(unix_secs: i64) -> Local {
    let mut tm = Tm { tm_sec: 0, tm_min: 0, tm_hour: 0, tm_mday: 1, tm_mon: 0, tm_year: 70, tm_wday: 4, tm_yday: 0, tm_isdst: 0, tm_gmtoff: 0, tm_zone: std::ptr::null() };
    let ok = unsafe { !localtime_r(&unix_secs, &mut tm).is_null() };
    if !ok {
        return Local { year: 1970, month: 1, day: 1, hour: 0, min: 0, sec: 0, weekday: 4 };
    }
    Local { year: tm.tm_year + 1900, month: (tm.tm_mon + 1) as u32, day: tm.tm_mday as u32, hour: tm.tm_hour as u32, min: tm.tm_min as u32, sec: tm.tm_sec as u32, weekday: tm.tm_wday as u32 }
}

pub fn now() -> Local {
    at(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0))
}

/// Hours since midnight as a fraction (13:30 -> 13.5).
pub fn hour_f(l: &Local) -> f32 {
    l.hour as f32 + l.min as f32 / 60.0 + l.sec as f32 / 3600.0
}

/// "13:05" or "1:05 PM".
pub fn clock_text(l: &Local, h24: bool) -> String {
    if h24 {
        format!("{:02}:{:02}", l.hour, l.min)
    } else {
        format!("{}:{:02} {}", if l.hour % 12 == 0 { 12 } else { l.hour % 12 }, l.min, if l.hour < 12 { "AM" } else { "PM" })
    }
}

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if is_leap(y) { 29 } else { 28 },
    }
}

/// Weekday of a date (0 = Sunday), Sakamoto's method.
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    ((y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d as i32) % 7) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_math() {
        assert_eq!(weekday(2026, 11, 27), 5, "27 Nov 2026 is a Friday");
        assert_eq!(weekday(2000, 1, 1), 6);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2026, 11), 30);
    }

    #[test]
    fn clock_text_and_now() {
        let l = Local { year: 2026, month: 1, day: 1, hour: 13, min: 5, sec: 0, weekday: 4 };
        assert_eq!(clock_text(&l, true), "13:05");
        assert_eq!(clock_text(&l, false), "1:05 PM");
        assert_eq!(clock_text(&Local { hour: 0, ..l }, false), "12:05 AM");
        let n = now();
        assert!(n.year >= 2024 && (1..=12).contains(&n.month) && n.hour < 24);
        assert!((hour_f(&l) - 13.0833).abs() < 0.01);
    }
}
