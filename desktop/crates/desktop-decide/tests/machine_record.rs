//! The machine's qualification record as the app reads it (#2138, "Done when"): only a record in which every check there is
//! passed, for the provider the app uses, qualifies a machine. What is proved: every other file is refused, over each check
//! taken out, failed or not run, and over generated sets of verdicts. What is assumed: the file is what the run on this
//! machine wrote.
use desktop_decide::{
    Check, Finding, NotQualified, Record, Verdict, Versions, forget_machine_record,
    keep_machine_record, machine_record_path, read_machine_record,
};
use proptest::prelude::*;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const PROVIDER: &str = "Example provider";

/// A path of the test's own, in a folder that does not exist yet.
fn record_file(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("machine-record-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("Agency").join("qualification.json")
}

fn record(checks: Vec<(Check, Verdict)>) -> Record {
    Record {
        versions: Versions {
            os: "ExampleOS 1.0".into(),
            provider: PROVIDER.into(),
        },
        public_key: "p256:key".into(),
        checks: checks
            .into_iter()
            .map(|(check, verdict)| Finding { check, verdict })
            .collect(),
    }
}

fn all_passed() -> Vec<(Check, Verdict)> {
    Check::ALL.map(|check| (check, Verdict::Passed)).to_vec()
}

fn answer_to(path: &Path, record: &Record) -> Result<(), NotQualified> {
    keep_machine_record(path, record).unwrap();
    read_machine_record(path, PROVIDER).map(|_| ())
}

#[test]
fn a_machine_with_no_record_is_not_qualified() {
    let path = record_file("none");
    assert_eq!(
        read_machine_record(&path, PROVIDER),
        Err(NotQualified::NoRecord)
    );
}

#[test]
fn a_record_in_which_every_check_passed_qualifies_the_machine() {
    let path = record_file("passed");
    assert_eq!(answer_to(&path, &record(all_passed())), Ok(()));
}

#[test]
fn a_record_that_lacks_a_check_does_not_qualify_the_machine() {
    let path = record_file("lacks");
    for lacking in Check::ALL {
        let checks = all_passed()
            .into_iter()
            .filter(|(check, _)| *check != lacking)
            .collect();
        let answer = answer_to(&path, &record(checks));
        assert_eq!(answer, Err(NotQualified::NotPassed), "without {lacking:?}");
    }
    let empty = answer_to(&path, &record(Vec::new()));
    assert_eq!(empty, Err(NotQualified::NotPassed));
}

#[test]
fn a_record_with_a_check_that_did_not_pass_does_not_qualify_the_machine() {
    let path = record_file("failed");
    for verdict in [Verdict::Failed("it signed".into()), Verdict::NotRun] {
        for failing in Check::ALL {
            let checks = all_passed()
                .into_iter()
                .map(|(check, passed)| {
                    let is_failing = check == failing;
                    (check, if is_failing { verdict.clone() } else { passed })
                })
                .collect();
            let answer = answer_to(&path, &record(checks));
            assert_eq!(answer, Err(NotQualified::NotPassed), "{failing:?}");
        }
        // A check that passed once and did not pass another time did not pass.
        let mut twice = all_passed();
        twice.push((Check::KeyLossIsReported, verdict));
        let answer = answer_to(&path, &record(twice));
        assert_eq!(answer, Err(NotQualified::NotPassed));
    }
}

#[test]
fn a_record_of_another_provider_does_not_qualify_the_machine() {
    let path = record_file("provider");
    keep_machine_record(&path, &record(all_passed())).unwrap();
    assert_eq!(
        read_machine_record(&path, "Another provider"),
        Err(NotQualified::AnotherProvider)
    );
}

#[test]
fn a_file_that_is_no_whole_record_does_not_qualify_the_machine() {
    let path = record_file("broken");
    keep_machine_record(&path, &record(all_passed())).unwrap();
    let whole = std::fs::read_to_string(&path).unwrap();
    let unknown = whole.replace("policy-accepted", "a-check-nobody-knows");
    for text in ["", "{}", "null", &whole[..whole.len() / 2], &unknown] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(
            read_machine_record(&path, PROVIDER),
            Err(NotQualified::Unreadable),
            "{text}"
        );
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(
        read_machine_record(&path, PROVIDER),
        Err(NotQualified::Unreadable),
        "a folder in its place"
    );
}

#[test]
fn a_run_that_starts_takes_the_earlier_record_away() {
    let path = record_file("forgotten");
    forget_machine_record(&path).expect("no earlier record is no failure");
    keep_machine_record(&path, &record(all_passed())).unwrap();
    forget_machine_record(&path).unwrap();
    assert_eq!(
        read_machine_record(&path, PROVIDER),
        Err(NotQualified::NoRecord)
    );
    std::fs::create_dir(&path).unwrap();
    assert!(
        forget_machine_record(&path).is_err(),
        "a record that stays is told, so that the run does not start"
    );
}

#[test]
fn the_record_is_in_the_folder_that_stays_on_the_machine() {
    let named = |name: &str| match name {
        "LOCALAPPDATA" => Some(OsString::from("/local")),
        _ => Some(OsString::from("/roaming")),
    };
    assert_eq!(
        machine_record_path(named),
        Some(PathBuf::from("/local/Agency/qualification.json"))
    );
    assert_eq!(machine_record_path(|_| None), None);
    assert_eq!(machine_record_path(|_| Some(OsString::new())), None);
}

fn verdict() -> impl Strategy<Value = Verdict> {
    prop_oneof![
        8 => Just(Verdict::Passed),
        1 => ".{0,12}".prop_map(Verdict::Failed),
        1 => Just(Verdict::NotRun),
    ]
}

proptest! {
    /// Over records with any checks, any number of times and with any verdicts: the file reads back as it was written, and the
    /// machine is qualified exactly when each check there is was made and none did not pass.
    #[test]
    fn a_machine_is_qualified_only_when_each_check_was_made_and_passed(
        made in prop::collection::vec(prop::option::weighted(0.97, verdict()), Check::ALL.len()),
        more in prop::collection::vec((prop::sample::select(Check::ALL.to_vec()), verdict()), 0..3),
    ) {
        let checks = Check::ALL.into_iter().zip(made);
        let checks = checks.filter_map(|(check, verdict)| Some((check, verdict?))).chain(more);
        let written = record(checks.collect());
        let is_each_passed = Check::ALL.into_iter().all(|check| {
            let mut answers = written.checks.iter().filter(|finding| finding.check == check).peekable();
            answers.peek().is_some() && answers.all(|finding| finding.verdict == Verdict::Passed)
        });
        prop_assert_eq!(&serde_json::from_str::<Record>(&written.to_json()).unwrap(), &written);
        let path = record_file("generated");
        prop_assert_eq!(answer_to(&path, &written).is_ok(), is_each_passed);
    }
}
