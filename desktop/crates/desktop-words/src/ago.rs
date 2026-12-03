//! How long ago something happened, by the web's rules (`fmt.relative` in `web/src/i18n/format.ts`), in the
//! words `relative.rs` takes from the browser's `Intl.RelativeTimeFormat`.
use crate::Words;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A count with its digits grouped by threes, as `Intl.NumberFormat` writes it in English and Japanese (1,234).
pub fn integer(count: usize) -> String {
    let digits = count.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// The whole units in `elapsed`, rounded as JavaScript's `Math.round` rounds the negative difference the web
/// formats: a half rounds towards fewer (150 seconds is 2 minutes). `elapsed` is at least one `unit`.
fn whole(elapsed: i64, unit: i64) -> usize {
    let count = (elapsed - unit / 2 + unit - 1) / unit;
    usize::try_from(count).unwrap_or(usize::MAX)
}

impl Words {
    /// How long ago a time `elapsed` milliseconds in the past was: "just now" under a minute, then minutes, hours
    /// under two days, then days. A time ahead of this clock is said as just now, since a node's clock may be
    /// a little ahead of the desktop's.
    pub fn ago(self, elapsed: i64) -> String {
        if elapsed < MINUTE {
            self.just_now().to_owned()
        } else if elapsed < HOUR {
            self.minutes_ago(whole(elapsed, MINUTE))
        } else if elapsed < 2 * DAY {
            self.hours_ago(whole(elapsed, HOUR))
        } else {
            self.days_ago(whole(elapsed, DAY))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_grouped_by_threes() {
        assert_eq!(integer(0), "0");
        assert_eq!(integer(999), "999");
        assert_eq!(integer(1_000), "1,000");
        assert_eq!(integer(123_456), "123,456");
        assert_eq!(integer(1_234_567), "1,234,567");
    }

    #[test]
    fn each_span_is_said_in_its_own_unit_at_the_webs_bounds() {
        let words = Words::English;
        assert_eq!(
            words.ago(-5 * MINUTE),
            "just now",
            "a time ahead of the clock"
        );
        assert_eq!(words.ago(MINUTE - 1), "just now");
        assert_eq!(words.ago(MINUTE), "1 minute ago");
        assert_eq!(words.ago(HOUR - 1), "60 minutes ago");
        assert_eq!(words.ago(HOUR), "1 hour ago");
        assert_eq!(words.ago(2 * DAY - 1), "48 hours ago");
        assert_eq!(words.ago(2 * DAY), "2 days ago");
        assert_eq!(words.ago(1_234 * DAY), "1,234 days ago");
    }

    #[test]
    fn a_half_rounds_as_the_web_rounds_it() {
        let words = Words::English;
        assert_eq!(words.ago(2 * MINUTE + MINUTE / 2), "2 minutes ago");
        assert_eq!(words.ago(2 * MINUTE + MINUTE / 2 + 1), "3 minutes ago");
        assert_eq!(words.ago(2 * DAY + DAY / 2), "2 days ago");
    }

    #[test]
    fn japanese_uses_its_own_words_for_two_days() {
        let words = Words::Japanese;
        assert_eq!(words.ago(0), "たった今");
        assert_eq!(words.ago(5 * MINUTE), "5 分前");
        assert_eq!(words.ago(26 * HOUR), "26 時間前");
        assert_eq!(words.ago(2 * DAY), "一昨日");
        assert_eq!(words.ago(3 * DAY), "3 日前");
    }
}
