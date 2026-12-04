//! The file store of the diagnostics (`diagnostics/<yyyy-mm>.jsonl`): one line for each payload, nothing twice, the caps
//! of a day and of the bytes, the retention, and a line a crash cut short.
use agency_adapters::diagnostics::FileDiagnostics;
use agency_core::ports::{DiagnosticStore, NotAppended};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::diagnostics::{
    payload_id, DiagnosticPayload, DiagnosticReport, StoredDiagnostic, MOST_PAYLOADS_A_DAY,
    MOST_STORE_BYTES,
};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const SAMPLE: &str = include_str!("../../../testdata/diagnostics.sample.json");

fn now() -> OffsetDateTime {
    clock::parse("2026-12-04T12:00:00Z").unwrap()
}

/// A payload that is its own: no two with a different `n` have one id.
fn payload(n: u64) -> StoredDiagnostic {
    let report: DiagnosticReport = serde_json::from_str(SAMPLE).unwrap();
    let mut payload: DiagnosticPayload = report.payloads[1].clone();
    payload.hang_ms = Some(n);
    StoredDiagnostic {
        received_at: clock::format(now()),
        client: report.client,
        app: report.app,
        os: report.os,
        device_class: report.device_class,
        payload,
    }
}

fn batch(from: u64, count: u64) -> Vec<StoredDiagnostic> {
    (from..from + count).map(payload).collect()
}

fn lines(root: &Path, file: &str) -> Vec<String> {
    std::fs::read_to_string(root.join("diagnostics").join(file))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn each_payload_is_one_line_that_reads_back_as_the_typed_value_in_a_file_of_its_own_month() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    let appended = store.append(now(), batch(1, 3)).unwrap();
    assert_eq!((appended.accepted, appended.duplicates), (3, 0));
    let written = lines(dir.path(), "2026-12.jsonl");
    assert_eq!(written.len(), 3);
    for (n, line) in written.iter().enumerate() {
        let kept: StoredDiagnostic = serde_json::from_str(line).unwrap();
        assert_eq!(kept, payload(n as u64 + 1));
        assert!(
            line.contains("\"receivedAt\":\"2026-12-04T12:00:00Z\"")
                && line.contains("\"deviceClass\":\"iPhone\"")
        );
    }
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir.path().join("diagnostics/2026-12.jsonl")), 0o600);
    assert_eq!(mode(&dir.path().join("diagnostics")), 0o700);
}

#[test]
fn a_payload_is_stored_once_in_a_batch_across_batches_and_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    let twice = [batch(1, 1), batch(1, 1), batch(2, 1)].concat();
    let first = store.append(now(), twice).unwrap();
    assert_eq!((first.accepted, first.duplicates), (2, 1));
    let again = store.append(now(), batch(1, 2)).unwrap();
    assert_eq!((again.accepted, again.duplicates), (0, 2));
    let restarted = FileDiagnostics::new(dir.path());
    let after = restarted.append(now(), batch(1, 3)).unwrap();
    assert_eq!(
        (after.accepted, after.duplicates),
        (1, 2),
        "the index is made from the files"
    );
    assert_eq!(lines(dir.path(), "2026-12.jsonl").len(), 3);
}

#[test]
fn at_most_two_hundred_payloads_are_stored_in_a_day_and_a_batch_that_passes_the_cap_stores_none() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    let day = MOST_PAYLOADS_A_DAY as u64;
    for start in (0..day - 1).step_by(20) {
        let count = 20.min(day - 1 - start);
        store.append(now(), batch(start, count)).unwrap();
    }
    assert_eq!(
        lines(dir.path(), "2026-12.jsonl").len(),
        MOST_PAYLOADS_A_DAY - 1
    );
    let refused = store.append(now(), batch(10_000, 2)).unwrap_err();
    let NotAppended::Full {
        retry_after_seconds,
    } = refused
    else {
        panic!("{refused:?}")
    };
    assert_eq!(
        retry_after_seconds,
        12 * 3600,
        "until the next UTC midnight"
    );
    assert_eq!(
        lines(dir.path(), "2026-12.jsonl").len(),
        MOST_PAYLOADS_A_DAY - 1,
        "neither was stored"
    );
    assert_eq!(
        store.append(now(), batch(10_000, 1)).unwrap().accepted,
        1,
        "one fits"
    );
    assert!(matches!(
        store.append(now(), batch(20_000, 1)),
        Err(NotAppended::Full { .. })
    ));
    let restarted = FileDiagnostics::new(dir.path());
    assert!(
        matches!(
            restarted.append(now(), batch(30_000, 1)),
            Err(NotAppended::Full { .. })
        ),
        "a restart does not reset the day"
    );
    let tomorrow = now() + Duration::days(1);
    assert_eq!(
        store.append(tomorrow, batch(40_000, 1)).unwrap().accepted,
        1,
        "the next day has its own cap"
    );
}

#[test]
fn a_duplicate_costs_nothing_of_the_cap_of_the_day() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    store.append(now(), batch(0, 199)).unwrap();
    let appended = store
        .append(now(), [batch(0, 5), batch(500, 1)].concat())
        .unwrap();
    assert_eq!((appended.accepted, appended.duplicates), (1, 5));
}

#[test]
fn the_store_takes_no_more_than_eight_mebibytes_in_all() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    let one_line = serde_json::to_string(&payload(1)).unwrap().len() as u64 + 1;
    // Filled up to a line short of the cap: one more fits, a second does not.
    let filler = MOST_STORE_BYTES - 2 * one_line + 1;
    std::fs::write(kept.join("2026-11.jsonl"), vec![b'x'; filler as usize]).unwrap();
    let store = FileDiagnostics::new(dir.path());
    assert_eq!(store.append(now(), batch(1, 1)).unwrap().accepted, 1);
    let filled: u64 = std::fs::read_dir(&kept)
        .unwrap()
        .flatten()
        .map(|entry| entry.metadata().unwrap().len())
        .sum();
    assert_eq!(
        filled,
        MOST_STORE_BYTES - one_line + 1,
        "the arithmetic of this test"
    );
    let refused = store.append(now(), batch(2, 1)).unwrap_err();
    let NotAppended::Full {
        retry_after_seconds,
    } = refused
    else {
        panic!("{refused:?}")
    };
    assert_eq!(retry_after_seconds, 86_400);
    assert_eq!(
        lines(dir.path(), "2026-12.jsonl").len(),
        1,
        "nothing of the refused one was stored"
    );
}

#[test]
fn a_month_file_ends_when_its_month_is_older_than_ninety_days_and_an_old_line_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    // The 90 days before 2026-12-04 begin on 2026-09-05: August is over, September ends after it.
    std::fs::write(kept.join("2026-08.jsonl"), "old\n").unwrap();
    let on_the_edge = |at: OffsetDateTime| {
        let mut one = payload(7);
        one.received_at = clock::format(at);
        serde_json::to_string(&one).unwrap() + "\n"
    };
    let september =
        on_the_edge(now() - Duration::days(91)) + &on_the_edge(now() - Duration::days(89));
    std::fs::write(kept.join("2026-09.jsonl"), september).unwrap();
    let store = FileDiagnostics::new(dir.path());
    let read = store.last(now(), 10);
    assert_eq!(read.len(), 1, "the line of 91 days ago is skipped");
    store.append(now(), batch(100, 1)).unwrap();
    assert!(
        !kept.join("2026-08.jsonl").exists(),
        "the month that ended before the retention is deleted"
    );
    assert!(
        kept.join("2026-09.jsonl").exists(),
        "September ended 65 days ago"
    );
}

#[test]
fn a_line_a_crash_cut_short_is_skipped_and_the_next_line_still_reads() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    let whole = serde_json::to_string(&payload(1)).unwrap();
    let cut = &serde_json::to_string(&payload(2)).unwrap()[..40];
    std::fs::write(kept.join("2026-12.jsonl"), format!("{whole}\n{cut}")).unwrap();
    let store = FileDiagnostics::new(dir.path());
    assert_eq!(store.last(now(), 10).len(), 1);
    store.append(now(), batch(3, 1)).unwrap();
    let hangs: Vec<Option<u64>> = store
        .last(now(), 10)
        .iter()
        .map(|one| one.payload.hang_ms)
        .collect();
    assert_eq!(
        hangs,
        [Some(1), Some(3)],
        "the new line did not join the cut one"
    );
}

#[test]
fn the_last_ones_come_oldest_first_and_only_as_many_as_asked() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    store.append(now(), batch(1, 5)).unwrap();
    let hangs = |count| -> Vec<Option<u64>> {
        store
            .last(now(), count)
            .iter()
            .map(|one| one.payload.hang_ms)
            .collect()
    };
    assert_eq!(hangs(2), [Some(4), Some(5)]);
    assert_eq!(hangs(50).len(), 5);
    assert!(hangs(0).is_empty());
    assert_eq!(payload_id(&payload(1).payload).len(), 64);
}

#[test]
fn a_line_that_ends_the_store_exactly_at_eight_mebibytes_still_fits() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    let one_line = serde_json::to_string(&payload(1)).unwrap().len() as u64 + 1;
    std::fs::write(
        kept.join("2026-11.jsonl"),
        vec![b'x'; (MOST_STORE_BYTES - one_line) as usize],
    )
    .unwrap();
    let store = FileDiagnostics::new(dir.path());
    assert_eq!(
        store.append(now(), batch(1, 1)).unwrap().accepted,
        1,
        "exactly the cap"
    );
    assert!(matches!(
        store.append(now(), batch(2, 1)),
        Err(NotAppended::Full { .. })
    ));
}

#[test]
fn a_month_file_is_kept_through_the_day_its_last_day_is_ninety_days_back_and_goes_the_day_after() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join("2026-10.jsonl"), "x\n").unwrap();
    let store = FileDiagnostics::new(dir.path());
    // 31 October 2026 is the 90th day back from 29 January 2027.
    let on_the_edge = clock::parse("2027-01-29T12:00:00Z").unwrap();
    store.append(on_the_edge, batch(1, 1)).unwrap();
    assert!(
        kept.join("2026-10.jsonl").exists(),
        "its last day is still within the 90 days' dates"
    );
    store
        .append(on_the_edge + Duration::days(1), batch(2, 1))
        .unwrap();
    assert!(!kept.join("2026-10.jsonl").exists());
}

#[test]
fn a_line_received_exactly_ninety_days_ago_is_read_and_one_a_second_older_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    let at = |offset: Duration, n: u64| {
        let mut one = payload(n);
        one.received_at = clock::format(now() - offset);
        serde_json::to_string(&one).unwrap() + "\n"
    };
    let text = at(Duration::days(90) + Duration::seconds(1), 1) + &at(Duration::days(90), 2);
    std::fs::write(kept.join("2026-09.jsonl"), text).unwrap();
    let hangs: Vec<Option<u64>> = FileDiagnostics::new(dir.path())
        .last(now(), 10)
        .iter()
        .map(|one| one.payload.hang_ms)
        .collect();
    assert_eq!(hangs, [Some(2)]);
}
