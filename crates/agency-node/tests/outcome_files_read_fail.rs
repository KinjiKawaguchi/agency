//! The file of an org's numbers is read whole or the read fails (agency#2905): a line that cannot be read is never left
//! out of what counts, a number is never entered after a read that missed one, and the answer says the file could not be
//! read without saying what a line holds. All figures here are made up.
mod common;

use agency_core::outcomes::{history, outcomes, record, record_new};
use agency_core::{kpis, ErrorKind};
use agency_node::export::export_to;
use agency_proto::observation::ObservationInput;
use agency_proto::outcome::{Currency, GoodWhen, Kpi, KpiKind, KpiUnit};
use common::{alice, id, Running};

const FILE: &str = "outcomes/acme.jsonl";
const GOOD: &str = r#"{"kpi":"revenue","date":"2026-11-20","value":1350000.0,"enteredAt":"2026-11-24T12:00:00Z","enteredBy":"alice","source":{"kind":"manual"}}"#;
/// A line a business number is in, that does not parse.
const SPOILED: &str = r#"{"kpi":"revenue","value":"9876543"#;

fn revenue() -> Kpi {
    Kpi {
        id: id("revenue"),
        label: "Monthly revenue".into(),
        kind: KpiKind::Business,
        unit: KpiUnit::Money {
            currency: Currency::parse("JPY").unwrap(),
        },
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

async fn node_with_numbers(lines: &[&str]) -> Running {
    let (alice, _) = alice().await;
    kpis::add(&alice.node, &id("acme"), revenue()).unwrap();
    let path = alice.data_dir().join(FILE);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    alice
}

fn kept(running: &Running) -> String {
    std::fs::read_to_string(running.data_dir().join(FILE)).unwrap()
}

fn input(date: &str) -> ObservationInput {
    ObservationInput {
        kpi: id("revenue"),
        date: agency_proto::Date::parse(date).unwrap(),
        value: 1.0,
        note: None,
        connector: None,
    }
}

fn says_line_two_could_not_be_read(words: &str) {
    assert!(
        words.contains("acme.jsonl of this node could not be read"),
        "{words}"
    );
    assert!(
        words.contains("line 2"),
        "the line is named by its number: {words}"
    );
    assert!(
        !words.contains("9876543"),
        "what the line holds is not in it: {words}"
    );
}

#[tokio::test]
async fn the_numbers_are_none_when_the_file_is_not_there_and_an_error_when_it_cannot_be_read() {
    let alice = node_with_numbers(&[GOOD]).await;
    assert_eq!(
        alice.node.store().observations(&id("other")).unwrap(),
        vec![]
    );
    assert_eq!(
        alice.node.store().observations(&id("acme")).unwrap().len(),
        1
    );
    std::fs::write(
        alice.data_dir().join(FILE),
        format!("{GOOD}\n\n{SPOILED}\n"),
    )
    .unwrap();
    let error = alice.node.store().observations(&id("acme")).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Internal);
    assert!(
        error.message.contains("line 3"),
        "a blank line before it is no entry, and is counted: {error:?}"
    );
    assert!(!error.message.contains("9876543"), "{error:?}");
}

#[tokio::test]
async fn a_number_is_not_entered_after_a_read_that_missed_one() {
    let alice = node_with_numbers(&[GOOD, SPOILED]).await;
    let before = kept(&alice);
    let error = record(&alice.node, &id("acme"), input("2026-11-21"))
        .await
        .unwrap_err();
    says_line_two_could_not_be_read(&error.message);
    let error = record_new(&alice.node, &id("acme"), input("2026-11-22"))
        .await
        .unwrap_err();
    says_line_two_could_not_be_read(&error.message);
    assert_eq!(kept(&alice), before, "nothing was entered");
}

#[tokio::test]
async fn the_series_and_the_history_fail_instead_of_counting_fewer_numbers() {
    let alice = node_with_numbers(&[GOOD, SPOILED]).await;
    let error = outcomes(&alice.node, &id("acme"), None).unwrap_err();
    says_line_two_could_not_be_read(&error.message);
    let error = history(&alice.node, &id("acme"), &id("revenue"), None).unwrap_err();
    says_line_two_could_not_be_read(&error.message);
}

#[tokio::test]
async fn an_export_fails_instead_of_leaving_numbers_out() {
    let alice = node_with_numbers(&[GOOD, SPOILED]).await;
    let to = tempfile::tempdir().unwrap();
    let error = export_to(&alice.node, &id("acme"), &to.path().join("export")).unwrap_err();
    says_line_two_could_not_be_read(&error.to_string());
}
