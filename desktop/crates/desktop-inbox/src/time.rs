//! The node's times: RFC 3339 in UTC, ending in `Z`, with fractional seconds allowed (`docs/protocol.md`).

/// Milliseconds since the Unix epoch of a node's time, or `None` for a text that is no such time: a time the
/// node did not give in its one form is not shown rather than guessed. Digits past milliseconds are dropped.
pub fn utc_millis(text: &str) -> Option<i64> {
    let (seconds, fraction) = match text.strip_suffix('Z')?.split_once('.') {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (text.strip_suffix('Z')?, None),
    };
    let bytes = seconds.as_bytes();
    if bytes.len() != 19 || [4, 7, 10, 13, 16].map(|at| bytes[at]) != *b"--T::" {
        return None;
    }
    let field = |from: usize, to: usize| -> Option<i64> {
        let digits = seconds.get(from..to)?;
        digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let (year, month, day) = (field(0, 4)?, field(5, 7)?, field(8, 10)?);
    let (hour, minute, second) = (field(11, 13)?, field(14, 16)?, field(17, 19)?);
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let millis = match fraction {
        None => 0,
        Some(digits) if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            format!("{digits:0<3}")[..3].parse().ok()?
        }
        Some(_) => return None,
    };
    let days = days_from_civil(year, month, day);
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1_000 + millis)
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 to a date of the proleptic Gregorian calendar (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::utc_millis;

    #[test]
    fn a_node_time_is_its_milliseconds_since_the_epoch() {
        assert_eq!(utc_millis("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(utc_millis("2026-11-24T12:00:00Z"), Some(1_795_521_600_000));
        assert_eq!(
            utc_millis("2026-11-24T12:00:00.123Z"),
            Some(1_795_521_600_123)
        );
        assert_eq!(
            utc_millis("2026-11-24T12:00:00.5Z"),
            Some(1_795_521_600_500)
        );
        assert_eq!(
            utc_millis("2026-11-24T12:00:00.123999Z"),
            Some(1_795_521_600_123)
        );
        assert_eq!(utc_millis("2024-02-29T23:59:59Z"), Some(1_709_251_199_000));
        assert_eq!(utc_millis("1969-12-31T23:59:59Z"), Some(-1_000));
    }

    #[test]
    fn only_the_protocols_one_form_is_read() {
        for text in [
            "",
            "2026-11-24T12:00:00",
            "2026-11-24T12:00:00+00:00",
            "2026-11-24 12:00:00Z",
            "2026-11-24T12:00Z",
            "2026-11-24T12:00:00.Z",
            "2026-11-24T12:00:00.1aZ",
            "2026-13-01T00:00:00Z",
            "2026-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-11-00T00:00:00Z",
            "2026-11-24T24:00:00Z",
            "2026-11-24T12:60:00Z",
            "2026-11-24T12:00:60Z",
            "+026-11-24T12:00:00Z",
            "２026-11-24T12:00:00Z",
        ] {
            assert_eq!(utc_millis(text), None, "{text:?}");
        }
    }
}
