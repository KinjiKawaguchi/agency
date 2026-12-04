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

/// A readable line received in the past, `pad` characters of reason long.
fn filler_line(pad: usize) -> String {
    let mut one = payload(9_999);
    one.received_at = "2026-11-30T12:00:00Z".to_owned();
    one.payload.termination_reason = Some("a".repeat(pad));
    serde_json::to_string(&one).unwrap() + "\n"
}

/// A month file of readable lines, received before today so that they cost nothing of the day's cap, that is exactly
/// `total` bytes long.
fn fill_to(root: &Path, file: &str, total: u64) {
    let (full, base) = (filler_line(200).len(), filler_line(0).len());
    let total = total as usize;
    let mut text = String::new();
    while total - text.len() > full + base {
        text += &filler_line(200);
    }
    let rest = total - text.len();
    text += &filler_line(rest - base);
    let dir = root.join("diagnostics");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(file), &text).unwrap();
    assert_eq!(
        std::fs::metadata(dir.join(file)).unwrap().len(),
        total as u64
    );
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
    fill_to(
        dir.path(),
        "2026-11.jsonl",
        MOST_STORE_BYTES - 2 * one_line + 1,
    );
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
    fill_to(dir.path(), "2026-11.jsonl", MOST_STORE_BYTES - one_line);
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

/// A payload of its own whose span ended `ago` before `now()`.
fn ended(n: u64, ago: Duration) -> StoredDiagnostic {
    let mut one = payload(n);
    one.payload.to = clock::format(now() - ago);
    one.payload.from = clock::format(now() - ago - Duration::hours(1));
    one
}

fn write_month(root: &Path, file: &str, kept: &[StoredDiagnostic]) {
    let dir = root.join("diagnostics");
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = kept
        .iter()
        .map(|one| serde_json::to_string(one).unwrap() + "\n")
        .collect();
    std::fs::write(dir.join(file), text).unwrap();
}

fn hang_ms_of(store: &FileDiagnostics) -> Vec<Option<u64>> {
    store
        .last(now(), 100)
        .iter()
        .map(|one| one.payload.hang_ms)
        .collect()
}

#[test]
fn a_payload_that_ended_exactly_ninety_days_ago_is_read_and_one_a_second_older_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let days = Duration::days(90);
    write_month(
        dir.path(),
        "2026-09.jsonl",
        &[
            ended(1, days + Duration::seconds(1)),
            ended(2, days),
            ended(3, days - Duration::seconds(1)),
        ],
    );
    assert_eq!(
        hang_ms_of(&FileDiagnostics::new(dir.path())),
        [Some(2), Some(3)]
    );
}

#[test]
fn the_first_write_rewrites_a_month_file_without_the_payloads_older_than_ninety_days() {
    let dir = tempfile::tempdir().unwrap();
    let days = Duration::days(90);
    write_month(
        dir.path(),
        "2026-09.jsonl",
        &[
            ended(1, days + Duration::seconds(1)),
            ended(2, days),
            ended(3, Duration::days(1)),
        ],
    );
    let store = FileDiagnostics::new(dir.path());
    store.append(now(), batch(100, 1)).unwrap();
    let written = lines(dir.path(), "2026-09.jsonl");
    let hangs: Vec<Option<u64>> = written
        .iter()
        .map(|line| {
            serde_json::from_str::<StoredDiagnostic>(line)
                .unwrap()
                .payload
                .hang_ms
        })
        .collect();
    assert_eq!(
        hangs,
        [Some(2), Some(3)],
        "only the one that ended 90 days and a second ago went"
    );
    let mode = std::fs::metadata(dir.path().join("diagnostics/2026-09.jsonl"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(!dir.path().join("diagnostics/2026-09.jsonl.tmp").exists());
}

#[test]
fn a_month_file_with_nothing_within_ninety_days_is_removed_and_its_bytes_stop_counting() {
    let dir = tempfile::tempdir().unwrap();
    let old = Duration::days(90) + Duration::seconds(1);
    write_month(dir.path(), "2026-08.jsonl", &[ended(1, old), ended(2, old)]);
    let store = FileDiagnostics::new(dir.path());
    store.append(now(), batch(100, 1)).unwrap();
    assert!(!dir.path().join("diagnostics/2026-08.jsonl").exists());
    assert_eq!(hang_ms_of(&store), [Some(100)]);
    // The 8 MiB cap counts only what is kept: a file full of old payloads leaves room.
    let kept = dir.path().join("diagnostics");
    std::fs::write(
        kept.join("2026-07.jsonl"),
        vec![b'x'; MOST_STORE_BYTES as usize],
    )
    .unwrap();
    let restarted = FileDiagnostics::new(dir.path());
    assert_eq!(restarted.append(now(), batch(200, 1)).unwrap().accepted, 1);
    assert!(
        !kept.join("2026-07.jsonl").exists(),
        "a file with no readable line is not kept"
    );
}

#[test]
fn a_payload_that_was_pruned_can_be_stored_again_and_one_that_is_kept_is_still_a_duplicate() {
    let dir = tempfile::tempdir().unwrap();
    let old = ended(1, Duration::days(91));
    let recent = ended(2, Duration::days(1));
    write_month(dir.path(), "2026-09.jsonl", &[old.clone(), recent.clone()]);
    let store = FileDiagnostics::new(dir.path());
    let appended = store.append(now(), vec![recent, old]).unwrap();
    assert_eq!((appended.accepted, appended.duplicates), (1, 1));
}

#[test]
fn the_files_are_pruned_again_on_the_first_write_of_a_later_day() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    store
        .append(now(), vec![ended(1, Duration::days(89))])
        .unwrap();
    store.append(now(), batch(2, 1)).unwrap();
    assert_eq!(lines(dir.path(), "2026-12.jsonl").len(), 2);
    let later = now() + Duration::days(2);
    store.append(later, batch(3, 1)).unwrap();
    let hangs: Vec<Option<u64>> = lines(dir.path(), "2026-12.jsonl")
        .iter()
        .map(|line| {
            serde_json::from_str::<StoredDiagnostic>(line)
                .unwrap()
                .payload
                .hang_ms
        })
        .collect();
    assert_eq!(
        hangs,
        [Some(2), Some(3)],
        "the first ended 91 days before the later day"
    );
}

#[test]
fn a_line_a_crash_cut_short_is_dropped_by_the_prune_whatever_bytes_it_holds() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("diagnostics");
    std::fs::create_dir_all(&kept).unwrap();
    let whole = serde_json::to_string(&payload(1)).unwrap();
    let mut bytes = format!("{whole}\n").into_bytes();
    bytes.extend_from_slice(&[b'{', b'"', 0xE3, 0x81]);
    std::fs::write(kept.join("2026-12.jsonl"), bytes).unwrap();
    let store = FileDiagnostics::new(dir.path());
    assert_eq!(
        hang_ms_of(&store),
        [Some(1)],
        "a cut inside a character does not hide the file"
    );
    store.append(now(), batch(3, 1)).unwrap();
    assert_eq!(hang_ms_of(&store), [Some(1), Some(3)]);
    assert_eq!(
        lines(dir.path(), "2026-12.jsonl").len(),
        2,
        "the cut line is gone"
    );
}

#[test]
fn a_new_line_starts_on_its_own_after_a_line_a_crash_cut_short_in_a_running_node() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileDiagnostics::new(dir.path());
    store.append(now(), batch(1, 1)).unwrap();
    let path = dir.path().join("diagnostics/2026-12.jsonl");
    let mut text = std::fs::read(&path).unwrap();
    text.extend_from_slice(&serde_json::to_vec(&payload(2)).unwrap()[..40]);
    std::fs::write(&path, text).unwrap();
    store.append(now(), batch(3, 1)).unwrap();
    assert_eq!(
        hang_ms_of(&store),
        [Some(1), Some(3)],
        "the new line did not join the cut one"
    );
}

#[test]
fn a_temporary_file_a_crash_left_behind_does_not_end_up_in_the_rewritten_file() {
    let dir = tempfile::tempdir().unwrap();
    let old = Duration::days(91);
    write_month(
        dir.path(),
        "2026-09.jsonl",
        &[ended(1, old), ended(2, Duration::days(1))],
    );
    let stale = dir.path().join("diagnostics/2026-09.jsonl.tmp");
    std::fs::write(&stale, vec![b'z'; 20_000]).unwrap();
    let store = FileDiagnostics::new(dir.path());
    store.append(now(), batch(100, 1)).unwrap();
    let written = lines(dir.path(), "2026-09.jsonl");
    assert_eq!(written.len(), 1);
    assert!(serde_json::from_str::<StoredDiagnostic>(&written[0]).is_ok());
    assert!(!stale.exists(), "the rename took the temporary file");
}

#[test]
fn a_month_file_with_nothing_to_remove_is_not_written_again() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    write_month(
        dir.path(),
        "2026-09.jsonl",
        &[ended(1, Duration::days(3)), ended(2, Duration::days(2))],
    );
    let path = dir.path().join("diagnostics/2026-09.jsonl");
    let before = std::fs::metadata(&path).unwrap().ino();
    FileDiagnostics::new(dir.path())
        .append(now(), batch(100, 1))
        .unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().ino(),
        before,
        "it was replaced by a copy"
    );
    assert_eq!(lines(dir.path(), "2026-09.jsonl").len(), 2);
}
