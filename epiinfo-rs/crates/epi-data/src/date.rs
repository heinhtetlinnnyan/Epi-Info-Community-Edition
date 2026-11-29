//! Calendar dates without a date library: days since 1970-01-01, with
//! Howard Hinnant's civil-calendar conversions.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    /// Days since 1970-01-01 (negative before).
    pub days: i32,
}

impl Date {
    /// `None` for an impossible date such as 2023-02-30.
    pub fn from_ymd(y: i32, m: u32, d: u32) -> Option<Date> {
        if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        let y = if m <= 2 { y - 1 } else { y };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = (m as i32 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d as i32 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Date { days: era * 146_097 + doe - 719_468 })
    }

    pub fn ymd(self) -> (i32, u32, u32) {
        let z = self.days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        (y, m, d)
    }

    /// Parse the date part of common forms: `2009-04-12`, `2009-04-12 00:00:00`,
    /// `2009-04-12T08:30:00`, `4/12/2009` (US month/day/year, as Epi Info
    /// exports). Two-digit years are not accepted (ambiguous).
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.trim();
        let date_part = s.split([' ', 'T']).next()?;
        if let Some((y, rest)) = date_part.split_once('-') {
            let (m, d) = rest.split_once('-')?;
            if y.len() != 4 {
                return None;
            }
            return Date::from_ymd(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
        }
        let mut it = date_part.split('/');
        let (m, d, y) = (it.next()?, it.next()?, it.next()?);
        if it.next().is_some() || y.len() != 4 {
            return None;
        }
        Date::from_ymd(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, m, d) = self.ymd();
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_known_days() {
        assert_eq!(Date::from_ymd(1970, 1, 1).unwrap().days, 0);
        assert_eq!(Date::from_ymd(2000, 3, 1).unwrap().days, 11_017);
        for days in -800_000..800_000 {
            let d = Date { days };
            let (y, m, dd) = d.ymd();
            assert_eq!(Date::from_ymd(y, m, dd), Some(d));
        }
    }

    #[test]
    fn parses_epi_info_forms() {
        let want = Date::from_ymd(2009, 4, 12);
        assert_eq!(Date::parse("2009-04-12"), want);
        assert_eq!(Date::parse("2009-04-12 00:00:00"), want);
        assert_eq!(Date::parse("4/12/2009"), want);
        assert_eq!(Date::parse("2009-02-29"), None);
        assert_eq!(Date::parse("12/4/09"), None);
        assert_eq!(Date::parse("Yes"), None);
    }
}
