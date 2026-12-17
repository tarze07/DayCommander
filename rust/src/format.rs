//! Text helpers: sizes, dates, fitting text into columns, DOS wildcards.

use std::time::SystemTime;

use regex::{Regex, RegexBuilder};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Compact size for the panel column: raw bytes below a million, then "1.4M", "50G".
pub fn format_size(bytes: u64) -> String {
    if bytes < 1_000_000 {
        return bytes.to_string();
    }

    const UNITS: [&str; 6] = ["K", "M", "G", "T", "P", "E"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if value < 10.0 {
        format!("{:.1}{}", (value * 10.0).floor() / 10.0, UNITS[unit])
    } else {
        format!("{}{}", value.round() as u64, UNITS[unit])
    }
}

/// Human size with a space and a unit: "0 B", "512 B", "1.8 GB".
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{} {}", value.round() as u64, UNITS[unit])
    }
}

/// Bytes with thousands separators: 2,345,678.
pub fn group_digits(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Display width of a string in terminal cells.
pub fn width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Pads or shortens `text` to exactly `cols` cells. Long names keep their end (the extension)
/// and get a "~" in the middle: "averyverylongname.txt" in 9 cells is "aver~.txt".
pub fn fit(text: &str, cols: usize) -> String {
    let w = width(text);
    if w <= cols {
        return format!("{text}{}", " ".repeat(cols - w));
    }

    if cols == 0 {
        return String::new();
    }

    if cols == 1 {
        return "~".to_string();
    }

    let tail_cols = match text.rfind('.') {
        Some(dot) if dot > 0 => width(&text[dot..]).min(cols / 2),
        _ => (cols / 3).min(cols - 1),
    };
    let head_cols = cols - 1 - tail_cols;
    let head = take_cols(text, head_cols);
    let tail = take_cols_from_end(text, tail_cols);
    let mut out = format!("{head}~{tail}");
    let used = width(&out);
    if used < cols {
        out.push_str(&" ".repeat(cols - used));
    }
    out
}

/// Cuts `text` to at most `cols` cells without padding.
pub fn take_cols(text: &str, cols: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let cw = c.width().unwrap_or(0);
        if used + cw > cols {
            break;
        }
        used += cw;
        out.push(c);
    }
    out
}

fn take_cols_from_end(text: &str, cols: usize) -> String {
    let mut chars = Vec::new();
    let mut used = 0;
    for c in text.chars().rev() {
        let cw = c.width().unwrap_or(0);
        if used + cw > cols {
            break;
        }
        used += cw;
        chars.push(c);
    }
    chars.iter().rev().collect()
}

/// Right-aligns `text` in `cols` cells (cutting from the left if too long).
pub fn right(text: &str, cols: usize) -> String {
    let w = width(text);
    if w >= cols { take_cols_from_end(text, cols) } else { format!("{}{text}", " ".repeat(cols - w)) }
}

/// Centres `text` in `cols` cells.
pub fn center(text: &str, cols: usize) -> String {
    let text = take_cols(text, cols);
    let w = width(&text);
    let left = (cols - w) / 2;
    format!("{}{text}{}", " ".repeat(left), " ".repeat(cols - w - left))
}

/// Local date and time parts from a system time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl DateTime {
    /// Converts with the local UTC offset when the platform tells it, otherwise UTC.
    pub fn from_system(time: SystemTime) -> DateTime {
        let secs = match time.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        } + crate::platform::utc_offset_seconds(time);
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        DateTime { year, month, day, hour: (rem / 3600) as u32, minute: (rem % 3600 / 60) as u32 }
    }
}

/// Days since 1970-01-01 to (year, month, day). Howard Hinnant's algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Panel column, 12 cells like ls/mc: "Dec 16 21:25" this year, "Feb 26  2015" otherwise.
pub fn panel_time(time: Option<SystemTime>, now: SystemTime) -> String {
    let Some(time) = time else {
        return String::new();
    };
    let t = DateTime::from_system(time);
    let n = DateTime::from_system(now);
    let month = MONTHS[(t.month - 1) as usize];
    if t.year == n.year {
        format!("{month} {:>2} {:02}:{:02}", t.day, t.hour, t.minute)
    } else {
        format!("{month} {:>2}  {:>4}", t.day, t.year)
    }
}

/// Full date for the status line: "2026-12-16 21:25".
pub fn full_time(time: Option<SystemTime>) -> String {
    match time {
        Some(time) => {
            let t = DateTime::from_system(time);
            format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute)
        }
        None => String::new(),
    }
}

/// Builds a case-insensitive regex for a DOS wildcard ("*.txt", "a?.log").
pub fn wildcard(pattern: &str) -> Regex {
    let mut re = String::from("^");
    for c in pattern.chars() {
        match c {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            _ => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    RegexBuilder::new(&re).case_insensitive(true).build().expect("escaped wildcard is always valid")
}

/// Splits "*.txt;*.cs, *.md" into single masks. Empty means everything.
pub fn parse_masks(text: &str) -> Vec<String> {
    let masks: Vec<String> =
        text.split([';', ',']).map(str::trim).filter(|m| !m.is_empty()).map(str::to_string).collect();
    if masks.is_empty() { vec!["*".to_string()] } else { masks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_compact() {
        assert_eq!(format_size(0), "0");
        assert_eq!(format_size(999_999), "999999");
        assert_eq!(format_size(1_500_000), "1.4M");
        assert_eq!(format_size(53_687_091_200), "50G");
    }

    #[test]
    fn bytes_are_human() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1_932_735_283), "1.8 GB");
        assert_eq!(format_bytes(50 * 1024 * 1024), "50 MB");
    }

    #[test]
    fn digits_are_grouped() {
        assert_eq!(group_digits(2_345_678), "2,345,678");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(1000), "1,000");
    }

    #[test]
    fn fit_pads_or_shortens_keeping_the_extension() {
        assert_eq!(fit("short", 8), "short   ");
        assert_eq!(fit("averyverylongname.txt", 9), "aver~.txt");
        assert_eq!(fit("abc", 1), "~");
        assert_eq!(width(&fit("zażółć gęślą jaźń.txt", 10)), 10);
        assert_eq!(width(&fit("日本語のファイル名.txt", 9)), 9);
    }

    #[test]
    fn wildcards_match_dos_style() {
        assert!(wildcard("*.txt").is_match("README.TXT"));
        assert!(!wildcard("*.txt").is_match("readme.md"));
        assert!(wildcard("a?.log").is_match("a1.log"));
        assert!(wildcard("*+regex(*").is_match("file.with+regex(chars)"));
        assert!(wildcard("*.*").is_match("anything.x"));
    }

    #[test]
    fn masks_split_on_semicolons_and_commas() {
        assert_eq!(parse_masks("*.txt; *.cs,*.md"), vec!["*.txt", "*.cs", "*.md"]);
        assert_eq!(parse_masks("  "), vec!["*"]);
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_438), (2025, 12, 16));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }
}
