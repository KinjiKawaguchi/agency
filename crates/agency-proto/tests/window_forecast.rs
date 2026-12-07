//! A usage window's forecast on the wire (docs/protocol.md, "Where a window is going").
use agency_proto::client::{UsageWindow, WindowForecast, WindowStatus};
use serde_json::json;

#[test]
fn a_window_with_no_forecast_is_written_without_the_key() {
    let window: UsageWindow = serde_json::from_value(json!({
        "name": "fiveHour", "lengthHours": 5, "utilization": 42, "resetsAt": "2026-11-24T15:00:00Z"
    }))
    .unwrap();
    assert_eq!(window.forecast, None);
    assert!(serde_json::to_value(&window)
        .unwrap()
        .get("forecast")
        .is_none());
}

#[test]
fn a_forecast_is_written_as_the_protocol_names_it() {
    let window: UsageWindow = serde_json::from_value(json!({
        "name": "sevenDay", "lengthHours": 168, "utilization": 42, "resetsAt": "2026-11-24T15:00:00Z",
        "forecast": { "projectedAtReset": 84, "status": "unused" }
    }))
    .unwrap();
    let forecast: &WindowForecast = window.forecast.as_ref().unwrap();
    assert_eq!(forecast.status, WindowStatus::Unused);
    assert_eq!(forecast.full_at, None);
    for (status, name) in [
        (WindowStatus::Unused, "unused"),
        (WindowStatus::OnPace, "onPace"),
        (WindowStatus::WillRunOut, "willRunOut"),
    ] {
        assert_eq!(serde_json::to_value(status).unwrap(), json!(name));
    }
}

#[test]
fn has_pace_is_written_by_that_name_and_left_out_when_the_node_does_not_say() {
    let said: WindowForecast = serde_json::from_value(json!({
        "projectedAtReset": 84, "hasPace": true, "status": "unused"
    }))
    .unwrap();
    assert_eq!(said.has_pace, Some(true));
    assert_eq!(serde_json::to_value(&said).unwrap()["hasPace"], json!(true));
    let silent: WindowForecast =
        serde_json::from_value(json!({ "projectedAtReset": 84, "status": "unused" })).unwrap();
    assert_eq!(silent.has_pace, None);
    assert!(serde_json::to_value(&silent)
        .unwrap()
        .get("hasPace")
        .is_none());
}
