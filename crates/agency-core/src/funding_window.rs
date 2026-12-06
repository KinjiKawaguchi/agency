//! Where one usage window is going: the use so far, taken at the same pace to the window's reset, and what that says
//! (docs/protocol.md, "Where a window is going"). The cut between a window that will go unused and one that is on
//! pace lives here and nowhere else; a client draws the status it is given.
use agency_proto::client::{UsageWindow, WindowForecast, WindowStatus};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::Timestamp;

/// A window that ends below this percent at its pace will go unused.
pub const UNUSED_BELOW_PERCENT: f64 = 85.0;
/// The share of a window that must have passed before its pace says anything: with less there is too little to
/// extrapolate from, and the window is taken to end where it stands.
pub const MIN_ELAPSED_SHARE: f64 = 0.02;

const SECONDS_PER_HOUR: f64 = 3600.0;

/// The forecast of `window` at `now`, or none when its reset has passed (the reading is out of date and says nothing
/// of the window that runs now) or its length is 0.
pub fn forecast_window(window: &UsageWindow, now: OffsetDateTime) -> Option<WindowForecast> {
    let resets_at = clock::parse(window.resets_at.as_str())?;
    let length = f64::from(window.length_hours) * SECONDS_PER_HOUR;
    let remaining = (resets_at - now).as_seconds_f64();
    if remaining <= 0.0 || length <= 0.0 {
        return None;
    }
    let used = f64::from(window.utilization);
    // Below 0 when the reset is further off than a window is long; a pace is taken only from a fiftieth on.
    let elapsed = length - remaining;
    let has_pace = elapsed >= length * MIN_ELAPSED_SHARE && used > 0.0;
    let projected = if has_pace {
        used * length / elapsed
    } else {
        used
    };
    let is_full = used >= 100.0;
    let will_run_out = is_full || projected > 100.0;
    let status = if will_run_out {
        WindowStatus::WillRunOut
    } else if has_pace && projected < UNUSED_BELOW_PERCENT {
        WindowStatus::Unused
    } else {
        WindowStatus::OnPace
    };
    let full_at = (!is_full && will_run_out).then(|| {
        let at = resets_at - Duration::seconds_f64(length)
            + Duration::seconds_f64(elapsed * 100.0 / used);
        Timestamp::parse(&clock::format(at)).ok()
    });
    Some(WindowForecast {
        projected_at_reset: projected.round() as u32,
        full_at: full_at.flatten(),
        has_pace: Some(has_pace),
        status,
    })
}
