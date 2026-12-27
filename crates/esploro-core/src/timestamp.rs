use std::time::{Duration, SystemTime, UNIX_EPOCH};

const NANOS_PER_SECOND: i128 = 1_000_000_000;
const NANOS_PER_DAY: i128 = 86_400 * NANOS_PER_SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Timestamp(i128);

impl Timestamp {
    pub(crate) fn now() -> Self {
        let nanos = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => duration.as_nanos() as i128,
            Err(error) => -(error.duration().as_nanos() as i128),
        };
        Self(nanos)
    }

    pub(crate) fn minus(self, duration: Duration) -> Self {
        Self(self.0 - duration.as_nanos() as i128)
    }

    pub(crate) fn within(self, earlier: Self, limit: Duration) -> bool {
        self.0 - earlier.0 < limit.as_nanos() as i128
    }

    pub(crate) fn days_since(self, earlier: Self) -> i64 {
        ((self.0 - earlier.0) / NANOS_PER_DAY) as i64
    }

    pub(crate) fn to_rfc3339(self) -> String {
        let seconds = self.0.div_euclid(NANOS_PER_SECOND) as i64;
        let nanos = self.0.rem_euclid(NANOS_PER_SECOND) as u32;
        let days = seconds.div_euclid(86_400);
        let time = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        let hour = time / 3_600;
        let minute = time % 3_600 / 60;
        let second = time % 60;
        let mut formatted =
            format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
        if nanos != 0 {
            if nanos.is_multiple_of(1_000_000) {
                formatted.push_str(&format!(".{:03}", nanos / 1_000_000));
            } else if nanos.is_multiple_of(1_000) {
                formatted.push_str(&format!(".{:06}", nanos / 1_000));
            } else {
                formatted.push_str(&format!(".{nanos:09}"));
            }
        }
        formatted.push_str("+00:00");
        formatted
    }
}

pub(crate) fn now_rfc3339() -> String {
    Timestamp::now().to_rfc3339()
}

pub(crate) fn parse_rfc3339(input: &str) -> Option<Timestamp> {
    let bytes = input.as_bytes();
    if bytes.len() < 20 {
        return None;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = parse_digits(bytes, 0..4)? as i64;
    let month = parse_digits(bytes, 5..7)?;
    let day = parse_digits(bytes, 8..10)?;
    let hour = parse_digits(bytes, 11..13)?;
    let minute = parse_digits(bytes, 14..16)?;
    let second = parse_digits(bytes, 17..19)?;
    if !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let mut index = 19;
    let mut nanos = 0u32;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        let count = index - start;
        if count == 0 || count > 9 {
            return None;
        }
        for &digit in &bytes[start..index] {
            nanos = nanos * 10 + u32::from(digit - b'0');
        }
        for _ in count..9 {
            nanos *= 10;
        }
    }
    let offset = match bytes.get(index) {
        Some(b'Z' | b'z') => {
            index += 1;
            0
        }
        Some(b'+' | b'-') => {
            let sign = if bytes[index] == b'-' { -1 } else { 1 };
            index += 1;
            if index + 5 > bytes.len() || bytes.get(index + 2) != Some(&b':') {
                return None;
            }
            let offset_hour = parse_digits(bytes, index..index + 2)?;
            let offset_minute = parse_digits(bytes, index + 3..index + 5)?;
            if offset_hour > 23 || offset_minute > 59 {
                return None;
            }
            index += 5;
            sign * (i64::from(offset_hour) * 3_600 + i64::from(offset_minute) * 60)
        }
        _ => return None,
    };
    if index != bytes.len() {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds =
        days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second)
            - offset;
    Some(Timestamp(
        i128::from(seconds) * NANOS_PER_SECOND + i128::from(nanos),
    ))
}

fn parse_digits(bytes: &[u8], range: std::ops::Range<usize>) -> Option<u32> {
    let mut value = 0u32;
    for &byte in bytes.get(range)? {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u32::from(byte - b'0');
    }
    Some(value)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_prime + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (year + i64::from(month <= 2), month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_parses_utc_timestamps() {
        let timestamp = parse_rfc3339("2026-06-04T11:14:15.123456789+00:00").unwrap();
        assert_eq!(
            timestamp.to_rfc3339(),
            "2026-06-04T11:14:15.123456789+00:00"
        );
        assert_eq!(
            parse_rfc3339("2026-06-04T11:14:15+00:00")
                .unwrap()
                .to_rfc3339(),
            "2026-06-04T11:14:15+00:00"
        );
        assert_eq!(
            parse_rfc3339("2026-06-04T11:14:15.120+00:00")
                .unwrap()
                .to_rfc3339(),
            "2026-06-04T11:14:15.120+00:00"
        );
    }

    #[test]
    fn applies_timezone_offsets_and_leap_days() {
        let utc = parse_rfc3339("2024-02-29T00:00:00Z").unwrap();
        let offset = parse_rfc3339("2024-02-28T19:00:00-05:00").unwrap();
        assert_eq!(utc, offset);
        assert_eq!(utc.to_rfc3339(), "2024-02-29T00:00:00+00:00");
    }

    #[test]
    fn rejects_invalid_timestamps() {
        for invalid in [
            "",
            "2026-06-04",
            "2026-13-04T11:14:15Z",
            "2026-06-31T11:14:15Z",
            "2025-02-29T11:14:15Z",
            "2026-06-04T24:00:00Z",
            "2026-06-04T11:60:00Z",
            "2026-06-04T11:14:60Z",
            "2026-06-04T11:14:15",
            "2026-06-04T11:14:15.Z",
            "2026-06-04T11:14:15.1234567890Z",
            "2026-06-04T11:14:15+25:00",
            "2026-06-04T11:14:15Ztrailing",
        ] {
            assert!(parse_rfc3339(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn computes_ages_and_day_counts() {
        let now = Timestamp::now();
        assert!(now.within(
            now.minus(Duration::from_secs(3_600)),
            Duration::from_secs(86_400)
        ));
        assert!(!now.within(
            now.minus(Duration::from_secs(15 * 86_400)),
            Duration::from_secs(14 * 86_400)
        ));
        assert_eq!(
            now.days_since(now.minus(Duration::from_secs(3 * 86_400))),
            3
        );
    }
}
