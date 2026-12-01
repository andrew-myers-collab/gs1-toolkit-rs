//! GS1 YYMMDD dates (GS1 General Specifications, section 7.12).
//!
//! - The century comes from a reference year (normally the current year).
//! - Day "00" means the day is not given; the date is then the month only.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// A parsed GS1 date. `day` is 0 when the label gives the month only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gs1Date {
    pub year: u32,
    pub month: u32,
    pub day: u32,
}

impl fmt::Display for Gs1Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.day == 0 {
            write!(
                f,
                "{:04}-{:02} (day not given, last day {:02})",
                self.year,
                self.month,
                days_in_month(self.year, self.month)
            )
        } else {
            write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
        }
    }
}

/// Return true for a Gregorian leap year.
pub fn is_leap(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Number of days in a month (1-12). Return 0 for a bad month.
pub fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Apply the GS1 century rule to a two-digit year.
///
/// If YY minus the reference YY is 51 to 99, use the previous century.
/// If it is -99 to -50, use the next century. Otherwise use the same century.
pub fn full_year(yy: u32, ref_year: u32) -> u32 {
    let century = ref_year / 100 * 100;
    let diff = yy as i64 - (ref_year % 100) as i64;
    if diff >= 51 {
        century - 100 + yy
    } else if diff <= -50 {
        century + 100 + yy
    } else {
        century + yy
    }
}

/// Parse a six-digit YYMMDD value.
pub fn parse_yymmdd(s: &str, ref_year: u32) -> Result<Gs1Date, String> {
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("date '{}' must be 6 digits (YYMMDD)", s));
    }
    let yy: u32 = s[0..2].parse().map_err(|_| "bad year".to_string())?;
    let month: u32 = s[2..4].parse().map_err(|_| "bad month".to_string())?;
    let day: u32 = s[4..6].parse().map_err(|_| "bad day".to_string())?;
    if month < 1 || month > 12 {
        return Err(format!("date '{}' has month {:02}; use 01-12", s, month));
    }
    let year = full_year(yy, ref_year);
    let max_day = days_in_month(year, month);
    if day > max_day {
        return Err(format!(
            "date '{}' has day {:02}; {:04}-{:02} has {} days",
            s, day, year, month, max_day
        ));
    }
    Ok(Gs1Date { year, month, day })
}

/// Parse a ten-digit YYMMDDhhmm value. Return the date, the hour and the minute.
/// The day must be given (day "00" is not allowed), hour 00-23, minute 00-59.
pub fn parse_yymmddhhmm(s: &str, ref_year: u32) -> Result<(Gs1Date, u32, u32), String> {
    if s.len() != 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("date and time '{}' must be 10 digits (YYMMDDhhmm)", s));
    }
    let d = parse_yymmdd(&s[0..6], ref_year)?;
    if d.day == 0 {
        return Err(format!("date '{}' has day 00; this AI needs the day", &s[0..6]));
    }
    let hour: u32 = s[6..8].parse().map_err(|_| "bad hour".to_string())?;
    let minute: u32 = s[8..10].parse().map_err(|_| "bad minute".to_string())?;
    if hour > 23 {
        return Err(format!("time '{}' has hour {:02}; use 00-23", &s[6..10], hour));
    }
    if minute > 59 {
        return Err(format!("time '{}' has minute {:02}; use 00-59", &s[6..10], minute));
    }
    Ok((d, hour, minute))
}

/// Gregorian year for a count of days since 1970-01-01.
pub fn year_from_days(days: i64) -> i64 {
    // Algorithm "civil_from_days" by Howard Hinnant (public domain).
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y + 1
    } else {
        y
    }
}

/// The current year from the system clock (UTC).
pub fn current_year() -> u32 {
    let secs = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs(),
        Err(_) => 0,
    };
    year_from_days((secs / 86_400) as i64) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn century_rule() {
        assert_eq!(full_year(26, 2026), 2026);
        assert_eq!(full_year(76, 2026), 2076); // diff 50: same century
        assert_eq!(full_year(77, 2026), 1977); // diff 51: previous century
        assert_eq!(full_year(0, 2026), 2000);
        assert_eq!(full_year(30, 2080), 2130); // diff -50: next century
        assert_eq!(full_year(31, 2080), 2031); // diff -49: same century
    }

    #[test]
    fn parses_valid_dates() {
        let d = parse_yymmdd("261231", 2026).unwrap();
        assert_eq!(d, Gs1Date { year: 2026, month: 12, day: 31 });
        assert_eq!(d.to_string(), "2026-12-31");
        assert!(parse_yymmdd("240229", 2026).is_ok());
    }

    #[test]
    fn day_zero_means_month_only() {
        let d = parse_yymmdd("270600", 2026).unwrap();
        assert_eq!(d.day, 0);
        assert_eq!(d.to_string(), "2027-06 (day not given, last day 30)");
    }

    #[test]
    fn rejects_bad_dates() {
        assert!(parse_yymmdd("261301", 2026).is_err()); // month 13
        assert!(parse_yymmdd("260001", 2026).is_err()); // month 00
        assert!(parse_yymmdd("250229", 2026).is_err()); // 2025 is not a leap year
        assert!(parse_yymmdd("260431", 2026).is_err()); // April has 30 days
        assert!(parse_yymmdd("2612", 2026).is_err());
        assert!(parse_yymmdd("26AB01", 2026).is_err());
    }

    #[test]
    fn leap_years() {
        assert!(is_leap(2000));
        assert!(is_leap(2024));
        assert!(!is_leap(1900));
        assert!(!is_leap(2026));
    }

    #[test]
    fn year_from_day_count() {
        // Day counts were cross-checked with an independent script.
        assert_eq!(year_from_days(0), 1970);
        assert_eq!(year_from_days(10_956), 1999); // 1999-12-31
        assert_eq!(year_from_days(10_957), 2000); // 2000-01-01
        assert_eq!(year_from_days(19_782), 2024); // 2024-02-29
        assert_eq!(year_from_days(20_787), 2026); // 2026-11-30
    }

    #[test]
    fn current_year_is_plausible() {
        assert!(current_year() >= 2024);
    }
}
