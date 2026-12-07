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

/// The protocol's form of a moment (`2026-11-24T12:00:00Z`, whole seconds), for the `at` of a decision. A moment
/// before 1970 or after the year 9999 is the nearest one the form can say.
pub fn utc_text(millis: i64) -> String {
    const LAST: i64 = 253_402_300_799_000;
    let millis = millis.clamp(0, LAST);
    let (days, second_of_day) = (
        millis.div_euclid(86_400_000),
        millis.rem_euclid(86_400_000) / 1_000,
    );
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        second_of_day / 3_600,
        second_of_day % 3_600 / 60,
        second_of_day % 60
    )
}

/// The date of a day counted from 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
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
    use super::{utc_millis, utc_text};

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
    fn a_moment_is_said_in_the_protocols_form() {
        assert_eq!(utc_text(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_text(1_795_521_600_999), "2026-11-24T12:00:00Z");
        assert_eq!(utc_text(1_709_251_199_000), "2024-02-29T23:59:59Z");
        assert_eq!(utc_text(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(utc_text(-5), "1970-01-01T00:00:00Z");
        assert_eq!(utc_text(i64::MAX), "9999-12-31T23:59:59Z");
    }

    /// What is said is read back as the same second, across leap days, century years and the end of each month.
    #[test]
    fn a_moment_said_is_read_back() {
        let mut millis = 0_i64;
        while millis < 4_102_444_800_000 {
            let said = utc_text(millis);
            assert_eq!(utc_millis(&said), Some(millis / 1_000 * 1_000), "{said}");
            millis += 86_399_999 * 7 + 13_579;
        }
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
