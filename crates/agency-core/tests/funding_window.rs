//! Where a usage window is going: the cut between "will go unused" and "on pace" lives in the core, and a window
//! whose reset has passed has no forecast.
use agency_core::funding_window::{forecast_window, MIN_ELAPSED_SHARE, UNUSED_BELOW_PERCENT};
use agency_proto::client::{UsageWindow, UsageWindowName, WindowForecast, WindowStatus};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::Timestamp;

const RESET: &str = "2026-11-24T12:00:00Z";

fn reset() -> OffsetDateTime {
    clock::parse(RESET).unwrap()
}

fn window(name: UsageWindowName, used: u32) -> UsageWindow {
    UsageWindow {
        name,
        length_hours: name.length_hours(),
        utilization: used,
        resets_at: Timestamp::parse(RESET).unwrap(),
        forecast: None,
    }
}

/// A five-hour window with `used` percent, `elapsed` seconds into it.
fn five_hour(used: u32, elapsed: i64) -> Option<WindowForecast> {
    let now = reset() - Duration::hours(5) + Duration::seconds(elapsed);
    forecast_window(&window(UsageWindowName::FiveHour, used), now)
}

fn status(used: u32, elapsed: i64) -> WindowStatus {
    five_hour(used, elapsed).unwrap().status
}

const HOUR: i64 = 3600;

#[test]
fn the_cut_is_85_percent_and_a_pace_that_ends_at_it_is_on_pace() {
    assert_eq!(UNUSED_BELOW_PERCENT, 85.0);
    // A fifth of the window used 17 percent ends at exactly 85.
    assert_eq!(status(17, HOUR), WindowStatus::OnPace, "at the cut");
    assert_eq!(status(16, HOUR), WindowStatus::Unused, "below the cut");
    assert_eq!(status(18, HOUR), WindowStatus::OnPace, "above the cut");
}

#[test]
fn a_window_that_passes_100_at_its_pace_will_run_out_and_one_that_ends_at_100_will_not() {
    let half = 5 * HOUR / 2;
    assert_eq!(status(50, half), WindowStatus::OnPace, "ends at 100");
    assert_eq!(status(51, half), WindowStatus::WillRunOut, "ends above 100");
    assert_eq!(five_hour(51, half).unwrap().projected_at_reset, 102);
}

#[test]
fn a_window_that_will_run_out_says_when_it_is_full() {
    let half = 5 * HOUR / 2;
    let forecast = five_hour(51, half).unwrap();
    let full_at = clock::parse(forecast.full_at.unwrap().as_str()).unwrap();
    // 51 percent in 9000 s: 100 percent in 17647 s from the window's start.
    let expected = reset() - Duration::hours(5) + Duration::seconds(17_647);
    assert!(
        (full_at - expected).abs() <= Duration::seconds(1),
        "{full_at}"
    );
    assert!(
        five_hour(50, half).unwrap().full_at.is_none(),
        "not before the reset"
    );
}

#[test]
fn a_full_window_will_run_out_and_has_no_time_it_fills_at() {
    let forecast = five_hour(100, 5 * HOUR / 2).unwrap();
    assert_eq!(forecast.status, WindowStatus::WillRunOut);
    assert_eq!(forecast.full_at, None);
    assert_eq!(forecast.projected_at_reset, 200);
}

#[test]
fn a_pace_says_nothing_before_a_fiftieth_of_the_window_has_passed() {
    assert_eq!(MIN_ELAPSED_SHARE, 0.02);
    let minimum = 5 * HOUR / 50;
    assert_eq!(
        status(1, minimum - 1),
        WindowStatus::OnPace,
        "too early to call it unused"
    );
    assert_eq!(
        five_hour(1, minimum - 1).unwrap().projected_at_reset,
        1,
        "ends where it stands"
    );
    assert_eq!(status(1, minimum), WindowStatus::Unused, "at the least");
    assert_eq!(
        status(5, minimum - 1),
        WindowStatus::OnPace,
        "too early to call it running out"
    );
    assert_eq!(status(5, minimum), WindowStatus::WillRunOut, "at the least");
}

#[test]
fn a_window_with_nothing_used_is_on_pace() {
    let forecast = five_hour(0, 2 * HOUR).unwrap();
    assert_eq!(forecast.status, WindowStatus::OnPace);
    assert_eq!(forecast.projected_at_reset, 0);
}

#[test]
fn the_projection_is_rounded_to_a_whole_percent() {
    // 1 percent in 2 of 5 hours ends at 2.5.
    assert_eq!(five_hour(1, 2 * HOUR).unwrap().projected_at_reset, 3);
    // 1 percent in 3 of 5 hours ends at 1.67.
    assert_eq!(five_hour(1, 3 * HOUR).unwrap().projected_at_reset, 2);
}

#[test]
fn a_window_whose_reset_has_passed_has_no_forecast() {
    let window = window(UsageWindowName::SevenDay, 40);
    assert!(forecast_window(&window, reset()).is_none(), "at the reset");
    assert!(forecast_window(&window, reset() + Duration::seconds(1)).is_none());
    assert!(forecast_window(&window, reset() - Duration::seconds(1)).is_some());
}

#[test]
fn a_window_of_no_length_has_no_forecast() {
    let mut empty = window(UsageWindowName::FiveHour, 10);
    empty.length_hours = 0;
    assert!(forecast_window(&empty, reset() - Duration::hours(1)).is_none());
}

#[test]
fn a_reset_further_off_than_the_window_is_long_takes_none_of_it_as_passed() {
    // The reading says more time is left than a window has: nothing has passed, and the use stands.
    let now = reset() - Duration::hours(9);
    let forecast = forecast_window(&window(UsageWindowName::FiveHour, 40), now).unwrap();
    assert_eq!(forecast.status, WindowStatus::OnPace);
    assert_eq!(forecast.projected_at_reset, 40);
}

#[test]
fn the_seven_day_window_is_taken_over_its_own_length() {
    // Half of 168 hours used 42 percent ends at 84.
    let now = reset() - Duration::hours(84);
    let forecast = forecast_window(&window(UsageWindowName::SevenDay, 42), now).unwrap();
    assert_eq!(forecast.status, WindowStatus::Unused);
    assert_eq!(forecast.projected_at_reset, 84);
}

#[test]
fn a_forecast_says_whether_its_projection_is_from_a_pace() {
    let minimum = 5 * HOUR / 50;
    assert_eq!(
        five_hour(1, minimum - 1).unwrap().has_pace,
        Some(false),
        "too early"
    );
    assert_eq!(
        five_hour(1, minimum).unwrap().has_pace,
        Some(true),
        "at the least"
    );
    assert_eq!(
        five_hour(0, 2 * HOUR).unwrap().has_pace,
        Some(false),
        "nothing used"
    );
    assert_eq!(
        five_hour(100, 2 * HOUR).unwrap().has_pace,
        Some(true),
        "a full window has one"
    );
}
