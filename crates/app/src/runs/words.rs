//! Numbers and times as people read them.

use std::time::Duration;

use jiff::{tz::TimeZone, Timestamp, ZonedDateTime};

/// Such as "350 ms", "4.2 s", "3 min 12 s" or "1 h 5 min".
pub fn duration(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0 => format!("{} ms", time.as_millis()),
        1..60 => format!("{:.1} s", (time.as_millis() / 100) as f64 / 10.),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

/// Such as "950", "12.3k" or "1.2M".
pub fn tokens(count: u64) -> String {
    match count {
        0..1_000 => count.to_string(),
        1_000..999_950 => format!("{:.1}k", count as f64 / 1e3),
        _ => format!("{:.1}M", count as f64 / 1e6),
    }
}

/// Dollars, from millionths of them.
pub fn cost(millionths: u64) -> String {
    let dollars = millionths as f64 / 1e6;
    // Many calls cost less than a cent.
    let digits = if dollars < 1. { 4 } else { 2 };
    format!("${dollars:.digits$}")
}

/// Such as "1 tool", or "3 tools".
pub fn count(number: u64, one: &str) -> String {
    let more = if number == 1 { "" } else { "s" };
    format!("{number} {one}{more}")
}

/// The time when it was today, and otherwise the day too.
pub(super) fn when(then: Timestamp, now: &ZonedDateTime) -> String {
    let then = then.to_zoned_datetime(TimeZone::system());
    let is_today = then.date() == now.date();
    let format = if is_today { "%H:%M" } else { "%-d %b, %H:%M" };
    then.strftime(format).to_string()
}

/// The first line of a text.
pub(super) fn first_line(text: &str) -> &str {
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or_default()
}
