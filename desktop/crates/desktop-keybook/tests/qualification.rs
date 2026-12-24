//! The machine's qualification record on disk (P16 of #2138): what a run saved is read back, a later run takes the place of
//! an earlier one, and anything that is not a whole record is none.
use desktop_decide::{Check, Finding, QualificationRecords, Record, Verdict, Versions};
use desktop_keybook::FileQualification;
use std::fs;
use std::path::PathBuf;

/// A folder of its own for one test, removed before and after it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "desktop-qualification-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn record(verdict: Verdict) -> Record {
    Record {
        versions: Versions {
            os: "ExampleOS 1.0".into(),
            provider: "Example provider 2.0".into(),
        },
        public_key: "p256:key".into(),
        machine_key: Some("p256:machine".into()),
        checks: vec![Finding {
            check: Check::PolicyAccepted,
            verdict,
        }],
    }
}

#[test]
fn a_saved_record_is_read_back_and_a_failed_run_takes_the_place_of_a_passed_one() {
    let folder = Folder::new("round");
    let mut file = FileQualification::at(folder.0.join("agency"));
    assert_eq!(file.load(), None, "no file is no record");
    assert!(!folder.0.exists(), "a read makes no folder");
    for verdict in [
        Verdict::Passed,
        Verdict::Failed("why".into()),
        Verdict::NotRun,
    ] {
        file.save(&record(verdict.clone())).unwrap();
        assert_eq!(file.load(), Some(record(verdict)));
    }
    let names: Vec<_> = fs::read_dir(folder.0.join("agency"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["qualification.json"], "nothing else is left");
}

#[test]
fn a_file_that_is_no_whole_record_is_none() {
    let folder = Folder::new("broken");
    let mut file = FileQualification::at(&folder.0);
    file.save(&record(Verdict::Passed)).unwrap();
    let path = folder.0.join("qualification.json");
    let good = fs::read_to_string(&path).unwrap();
    let broken = [
        String::new(),
        good[..good.len() / 2].to_owned(),
        good.replace("policy-accepted", "a-check-this-app-does-not-know"),
        good.replace("\"passed\"", "\"perhaps\""),
        // A record, with blank after it past the size cap.
        format!("{good}{}", " ".repeat(64 * 1024)),
    ];
    for text in broken {
        fs::write(&path, &text).unwrap();
        assert_eq!(file.load(), None, "{:.60}", text);
    }
    fs::write(&path, good).unwrap();
    assert!(file.load().is_some());
}
