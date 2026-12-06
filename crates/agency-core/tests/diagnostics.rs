//! What a node does with a report of diagnostics: which payloads it keeps, drops or refuses whole, and that it hands
//! the store nothing but the typed value.
use agency_core::diagnostics::{receive, Refused};
use agency_core::ports::{Appended, DiagnosticStore, NotAppended};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::diagnostics::{DiagnosticIntake, StoredDiagnostic};
use serde_json::{json, Value};
use std::sync::Mutex;

const SAMPLE: &str = include_str!("../../../testdata/diagnostics.sample.json");

fn now() -> OffsetDateTime {
    clock::parse("2026-12-04T12:00:00Z").unwrap()
}

/// A store that keeps what it is given and answers as told.
#[derive(Default)]
struct Recorder {
    kept: Mutex<Vec<StoredDiagnostic>>,
    full: Option<u64>,
    duplicates: u64,
}

impl DiagnosticStore for Recorder {
    fn append(
        &self,
        _: OffsetDateTime,
        batch: Vec<StoredDiagnostic>,
    ) -> Result<Appended, NotAppended> {
        if let Some(retry_after_seconds) = self.full {
            return Err(NotAppended::Full {
                retry_after_seconds,
            });
        }
        let accepted = batch.len() as u64;
        self.kept.lock().unwrap().extend(batch);
        Ok(Appended {
            accepted,
            duplicates: self.duplicates,
        })
    }

    fn last(&self, _: OffsetDateTime, _: usize) -> Vec<StoredDiagnostic> {
        self.kept.lock().unwrap().clone()
    }
}

fn sample() -> Value {
    serde_json::from_str(SAMPLE).unwrap()
}

fn intake(report: Value) -> DiagnosticIntake {
    serde_json::from_value(report).unwrap()
}

/// The counts of a report with its first payload changed by `edit`, and how many payloads reached the store.
fn with_first_payload(edit: impl FnOnce(&mut Value)) -> (u64, u64, usize) {
    let mut report = sample();
    report["payloads"] = json!([report["payloads"][0].clone()]);
    edit(&mut report["payloads"][0]);
    counts(report)
}

fn counts(report: Value) -> (u64, u64, usize) {
    let store = Recorder::default();
    let answer = receive(&store, now(), intake(report)).unwrap();
    let kept = store.kept.lock().unwrap().len();
    (answer.accepted, answer.dropped, kept)
}

#[test]
fn a_good_report_is_kept_whole_with_the_nodes_time_and_the_reports_identity() {
    let store = Recorder::default();
    let answer = receive(&store, now(), intake(sample())).unwrap();
    assert_eq!(
        (answer.accepted, answer.duplicates, answer.dropped),
        (4, 0, 0)
    );
    let kept = store.kept.lock().unwrap();
    assert_eq!(kept[0].received_at, "2026-12-04T12:00:00Z");
    assert_eq!(
        (kept[0].os.as_str(), kept[0].app.build.as_str()),
        ("iOS 26.1", "412")
    );
    assert_eq!(kept[0].payload.frames.len(), 2);
}

#[test]
fn a_report_without_a_payload_or_with_more_than_twenty_is_refused_whole() {
    let mut none = sample();
    none["payloads"] = json!([]);
    let store = Recorder::default();
    assert!(matches!(
        receive(&store, now(), intake(none)),
        Err(Refused::Malformed(_))
    ));
    for count in [20usize, 21] {
        let mut many = sample();
        let one = many["payloads"][0].clone();
        many["payloads"] = json!(vec![one; count]);
        let result = receive(&store, now(), intake(many));
        assert_eq!(
            matches!(result, Err(Refused::Malformed(_))),
            count == 21,
            "{count}"
        );
    }
    assert_eq!(
        store.kept.lock().unwrap().len(),
        20,
        "only the twenty were handed over"
    );
}

#[test]
fn a_payload_with_more_than_128_frames_is_dropped_and_128_are_kept() {
    let frame = sample()["payloads"][0]["frames"][0].clone();
    assert_eq!(
        with_first_payload(|p| p["frames"] = json!(vec![frame.clone(); 128])),
        (1, 0, 1)
    );
    assert_eq!(
        with_first_payload(|p| p["frames"] = json!(vec![frame.clone(); 129])),
        (0, 1, 0)
    );
}

#[test]
fn each_text_has_its_cap_and_no_control_character() {
    let long = |n: usize| "a".repeat(n);
    assert_eq!(
        with_first_payload(|p| p["frames"][0]["binary"] = json!(long(128))),
        (1, 0, 1)
    );
    assert_eq!(
        with_first_payload(|p| p["frames"][0]["binary"] = json!(long(129))),
        (0, 1, 0)
    );
    assert_eq!(
        with_first_payload(|p| p["terminationReason"] = json!(long(200))),
        (1, 0, 1)
    );
    assert_eq!(
        with_first_payload(|p| p["terminationReason"] = json!(long(201))),
        (0, 1, 0)
    );
    assert_eq!(
        with_first_payload(|p| p["frames"][0]["binary"] = json!("Agency\u{7}Kit")),
        (0, 1, 0)
    );
    assert_eq!(
        with_first_payload(|p| p["terminationReason"] = json!("a\u{202e}b")),
        (0, 1, 0)
    );
    assert_eq!(
        with_first_payload(|p| p["frames"][0]["binary"] = json!("")),
        (0, 1, 0)
    );
}

/// Whether the node refuses `report` whole, handing the store nothing.
fn is_refused_whole(report: Value) -> bool {
    let store = Recorder::default();
    let result = receive(&store, now(), intake(report));
    matches!(result, Err(Refused::Malformed(_))) && store.kept.lock().unwrap().is_empty()
}

fn with_label(field: &str, value: Value) -> Value {
    let mut report = sample();
    match field {
        "os" => report["os"] = value,
        other => report["app"][other] = value,
    }
    report
}

#[test]
fn a_report_whose_os_version_or_build_is_not_a_label_is_refused_whole_and_stores_nothing() {
    for field in ["os", "version", "build"] {
        let long = |n: usize| json!("a".repeat(n));
        assert_eq!(
            counts(with_label(field, long(64))),
            (4, 0, 4),
            "{field} of 64"
        );
        assert_eq!(
            counts(with_label(field, long(1))),
            (4, 0, 4),
            "{field} of 1"
        );
        for (what, value) in [
            ("65 characters", long(65)),
            ("nothing", json!("")),
            ("a line break", json!("iOS\n26")),
            ("a null character", json!("1\u{0}")),
            ("a right-to-left override", json!("1\u{202e}0")),
        ] {
            assert!(
                is_refused_whole(with_label(field, value)),
                "{field} of {what}"
            );
        }
    }
}

#[test]
fn a_binary_is_a_file_name_of_one_to_128_characters() {
    for good in [
        "AgencyKit",
        "libswiftCore.dylib",
        "a.b",
        "...",
        ".hidden",
        "a b",
    ] {
        assert_eq!(
            with_first_payload(|p| p["frames"][0]["binary"] = json!(good)),
            (1, 0, 1),
            "{good:?}"
        );
    }
    for bad in [
        "/usr/lib/libSystem.dylib",
        "usr/lib",
        "lib/",
        "a/b",
        "C:\\Users\\someone\\app.exe",
        "a\\b",
        ".",
        "..",
        "",
    ] {
        assert_eq!(
            with_first_payload(|p| p["frames"][0]["binary"] = json!(bad)),
            (0, 1, 0),
            "{bad:?}"
        );
    }
}

#[test]
fn a_uuid_is_eight_four_four_four_twelve_hexadecimal_digits() {
    for good in [
        "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D",
        "5b1e6c4a-2d3f-4a7b-9c8d-0e1f2a3b4c5d",
    ] {
        assert_eq!(
            with_first_payload(|p| p["frames"][0]["uuid"] = json!(good)),
            (1, 0, 1),
            "{good}"
        );
    }
    for bad in [
        "",
        "not-a-uuid",
        "5B1E6C4A2D3F4A7B9C8D0E1F2A3B4C5D",
        "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5",
        "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5DE",
        "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5G",
        "5B1E6C4A_2D3F_4A7B_9C8D_0E1F2A3B4C5D",
    ] {
        assert_eq!(
            with_first_payload(|p| p["frames"][0]["uuid"] = json!(bad)),
            (0, 1, 0),
            "{bad:?}"
        );
    }
}

#[test]
fn a_kind_the_node_does_not_know_or_a_field_of_the_wrong_type_drops_that_payload_only() {
    let mut report = sample();
    report["payloads"][1]["kind"] = json!("explosion");
    report["payloads"][2]["frames"] = json!("none");
    assert_eq!(counts(report), (2, 2, 2));
}

#[test]
fn the_span_runs_forward_ended_within_ninety_days_and_not_more_than_a_day_ahead() {
    let at = |offset: Duration| clock::format(now() + offset);
    let span = |from: Duration, to: Duration| {
        with_first_payload(|p| {
            p["from"] = json!(at(from));
            p["to"] = json!(at(to));
        })
    };
    let (day, hour) = (Duration::days(1), Duration::hours(1));
    assert_eq!(span(-hour, Duration::ZERO), (1, 0, 1));
    assert_eq!(
        span(Duration::ZERO, Duration::ZERO),
        (1, 0, 1),
        "an instant"
    );
    assert_eq!(span(Duration::ZERO, -hour), (0, 1, 0), "backwards");
    assert_eq!(
        span(-Duration::days(91), -Duration::days(90)),
        (1, 0, 1),
        "ended exactly 90 days ago"
    );
    assert_eq!(
        span(
            -Duration::days(91),
            -Duration::days(90) - Duration::seconds(1)
        ),
        (0, 1, 0)
    );
    assert_eq!(span(-hour, day), (1, 0, 1), "a day after");
    assert_eq!(span(-hour, day + Duration::seconds(1)), (0, 1, 0));
    assert_eq!(
        with_first_payload(|p| p["from"] = json!("yesterday")),
        (0, 1, 0),
        "not a time"
    );
    assert_eq!(
        with_first_payload(|p| p["to"] = json!("2026-12-04 08:00")),
        (0, 1, 0),
        "not RFC 3339"
    );
}

#[test]
fn what_the_type_does_not_name_never_reaches_the_store() {
    let mut report = sample();
    report["payloads"][0]["homeDirectory"] = json!("/Users/someone");
    report["payloads"][0]["frames"][0]["symbol"] = json!("secretFunction");
    report["accountEmail"] = json!("someone@example.com");
    let store = Recorder::default();
    receive(&store, now(), intake(report)).unwrap();
    let text = serde_json::to_string(&*store.kept.lock().unwrap()).unwrap();
    for leaked in ["someone", "secretFunction", "homeDirectory"] {
        assert!(!text.contains(leaked), "{leaked}");
    }
}

#[test]
fn the_stores_counts_and_its_refusal_are_passed_on() {
    let duplicates = Recorder {
        duplicates: 3,
        ..Recorder::default()
    };
    let answer = receive(&duplicates, now(), intake(sample())).unwrap();
    assert_eq!((answer.accepted, answer.duplicates), (4, 3));
    let full = Recorder {
        full: Some(120),
        ..Recorder::default()
    };
    assert!(matches!(
        receive(&full, now(), intake(sample())),
        Err(Refused::Full {
            retry_after_seconds: 120
        })
    ));
}
