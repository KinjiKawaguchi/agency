//! The lasting record of the decisions a team's node applied (docs/protocol.md, "The decision record"): one line
//! for each decision applied, none for a copy or a refusal, the member and device the node verified, the text only
//! when the node's owner asked for it, and a day's lines dropped whole once the day is too old, and never served
//! after that, whether or not anything else is written.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::applied_decisions::{applied_decisions, RecordQuery};
use agency_core::decisions::{accept_envelope, Accepted, Decided};
use agency_core::seats;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::{alice, decide_as, device, id, joined_bob, sign_answer, signed_answer, Running};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

fn team_dir(running: &Running) -> PathBuf {
    running.data_dir().join("audit").join("acme").join("app")
}

/// The files of the record, by name (one for each day).
fn day_files(running: &Running) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(team_dir(running))
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Every line of the record, oldest first, as written.
fn lines(running: &Running) -> Vec<Value> {
    day_files(running)
        .iter()
        .flat_map(|name| {
            std::fs::read_to_string(team_dir(running).join(name))
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect::<Vec<Value>>()
        })
        .collect()
}

async fn accept(running: &Running, signed: Signed<Envelope>) -> agency_core::Result<Accepted> {
    accept_envelope(&running.node, &id("acme"), &id("app"), signed).await
}

/// A priority decision on `app#12`, a decision that needs no request waiting, signed by `key` at the node's time.
fn prioritize(running: &Running, key: &AccountKey, byte: u8) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::Prioritize,
        org: id("acme"),
        team: id("app"),
        target: "app#12".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("high".into()),
            seen: None,
        },
        account: running.node.account(),
        at: running.node.now_text(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

/// A second device of the account, added by the first.
async fn second_device(running: &Running, first: &AccountKey) -> AccountKey {
    let key = AccountKey::generate();
    let id = first.public().device_id();
    let signer = agency_core::devices::DeviceSigner {
        id: &id,
        key: first,
    };
    let added =
        agency_core::devices::add_device(&running.node, "Second", &key.public(), Some(&signer))
            .await
            .unwrap();
    assert!(
        added
            .iter()
            .all(|(_, outcome)| matches!(outcome, agency_core::devices::Added::Done(_))),
        "{added:?}"
    );
    key
}

#[tokio::test]
async fn an_applied_decision_is_one_line_with_the_device_that_signed_it() {
    let (alice, _) = alice().await;
    let first = device(&alice).await;
    let second = second_device(&alice, &first).await;

    let signed = signed_answer(&alice, &second, "r-1", "a");
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );

    let kept = lines(&alice);
    assert_eq!(kept.len(), 1, "{kept:?}");
    let line = &kept[0];
    assert_eq!(line["id"], signed.body.id.as_str());
    assert_eq!(line["appliedAt"], "2026-11-24T12:00:00Z");
    assert_eq!(line["kind"], "answer");
    assert_eq!(line["target"], "r-1");
    assert_eq!(line["member"], "alice");
    assert_eq!(
        line["device"],
        second.public().device_id().as_str(),
        "the device that signed, not the member's first"
    );
    for absent in ["answeredFor", "text", "choice"] {
        assert!(line.get(absent).is_none(), "{absent} is left out: {line}");
    }
}

#[tokio::test]
async fn a_copy_and_a_refused_decision_add_no_line() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    let signed = signed_answer(&alice, &key, "r-1", "a");
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );
    assert_eq!(lines(&alice).len(), 1);

    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Duplicate);
    assert_eq!(lines(&alice).len(), 1, "a copy is not a second decision");

    let refused = accept(&alice, signed_answer(&alice, &key, "r-99", "a"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden);
    assert_eq!(
        lines(&alice).len(),
        1,
        "no request waits there: nothing was decided"
    );
}

#[tokio::test]
async fn a_priority_decision_is_a_line_too() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    let signed = prioritize(&alice, &key, 7);
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );
    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Duplicate);

    let kept = lines(&alice);
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0]["kind"].as_str(), kept[0]["target"].as_str()),
        (Some("prioritize"), Some("app#12"))
    );
    assert!(
        kept[0].get("choice").is_none(),
        "what was said is not kept by default"
    );
}

fn with_words(running: &Running, key: &AccountKey) -> Signed<Envelope> {
    let payload = Payload {
        text: "Ship it.".into(),
        choice: Some("approve".into()),
        seen: None,
    };
    sign_answer(running, key, "r-1", payload)
}

#[tokio::test]
async fn what_was_said_is_not_kept_unless_the_owner_asks() {
    let (alice, _) = alice().await;
    let key = common::hardware_device(&alice).await;
    assert_eq!(
        accept(&alice, with_words(&alice, &key)).await.unwrap(),
        Accepted::Applied
    );

    let file = team_dir(&alice).join(&day_files(&alice)[0]);
    let raw = std::fs::read_to_string(file).unwrap();
    assert!(
        !raw.contains("Ship it.") && !raw.contains("approve"),
        "{raw}"
    );
}

#[tokio::test]
async fn what_was_said_is_kept_when_the_owner_asks() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.audit.keep_text = true)
        .unwrap();
    let key = common::hardware_device(&alice).await;
    assert_eq!(
        accept(&alice, with_words(&alice, &key)).await.unwrap(),
        Accepted::Applied
    );

    let kept = lines(&alice);
    assert_eq!(kept[0]["text"], "Ship it.");
    assert_eq!(kept[0]["choice"], "approve");
}

#[tokio::test]
async fn a_member_who_answers_for_a_seat_is_the_member_and_the_seat_is_named() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    seats::add_seat(
        &alice.node,
        &id("acme"),
        Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("bob")]),
    )
    .unwrap();
    alice
        .node
        .update_config(|config| {
            let people = &mut config.teams[0].people;
            people.insert("finance".into(), id("carol"));
            people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    set_requests(&memory, &[("r-5", "finance"), ("r-6", "reviewer")]);
    let key = device(&bob).await;

    let answered = decide_as(&bob, &key, "r-5", common::answer("a"))
        .await
        .unwrap();
    assert_eq!(answered, Decided::Delivered);
    let own = decide_as(&bob, &key, "r-6", common::answer("a"))
        .await
        .unwrap();
    assert_eq!(own, Decided::Delivered);

    let kept = lines(&alice);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert_eq!(
        (kept[0]["member"].as_str(), kept[0]["answeredFor"].as_str()),
        (Some("bob"), Some("carol"))
    );
    assert_eq!(kept[0]["device"], key.public().device_id().as_str());
    assert_eq!(kept[1]["member"], "bob");
    assert!(
        kept[1].get("answeredFor").is_none(),
        "his own request answers for no one"
    );
}

fn set_requests(memory: &Memory, requests: &[(&str, &str)]) {
    let mut state = memory.lock().unwrap();
    for (request, to) in requests {
        state
            .requests
            .push(((*request).into(), format!("Question {request}")));
        state.to.insert((*request).into(), (*to).into());
    }
}

#[tokio::test]
async fn a_day_older_than_keep_days_is_dropped_whole_and_the_day_on_the_edge_stays() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.audit.keep_days = 3)
        .unwrap();
    let key = device(&alice).await;
    let mut byte = 200;
    let mut apply = |alice: &Running| {
        byte += 1;
        prioritize(alice, &key, byte)
    };

    accept(&alice, apply(&alice)).await.unwrap(); // 2026-11-24
    alice.clock.advance(Duration::days(2));
    accept(&alice, apply(&alice)).await.unwrap(); // 2026-11-26
    alice.clock.advance(Duration::days(1));
    accept(&alice, apply(&alice)).await.unwrap(); // 2026-11-27, three days after the first
    assert_eq!(
        day_files(&alice),
        ["2026-11-24.jsonl", "2026-11-26.jsonl", "2026-11-27.jsonl"],
        "the day three days ago is within keepDays"
    );

    alice.clock.advance(Duration::days(1));
    accept(&alice, apply(&alice)).await.unwrap(); // 2026-11-28
    assert_eq!(
        day_files(&alice),
        ["2026-11-26.jsonl", "2026-11-27.jsonl", "2026-11-28.jsonl"],
        "the day four days ago is gone"
    );
    assert_eq!(lines(&alice).len(), 3);
}

#[tokio::test]
async fn the_record_is_private_to_the_account() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    accept(&alice, signed_answer(&alice, &key, "r-1", "a"))
        .await
        .unwrap();

    let mode = |path: PathBuf| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let dir = team_dir(&alice);
    assert_eq!(mode(dir.clone()), 0o700);
    assert_eq!(mode(dir.parent().unwrap().to_owned()), 0o700);
    assert_eq!(mode(alice.data_dir().join("audit")), 0o700);
    assert_eq!(mode(dir.join(&day_files(&alice)[0])), 0o600);
}

#[tokio::test]
async fn a_line_that_cannot_be_kept_does_not_undo_the_decision() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    std::fs::write(
        alice.data_dir().join("audit"),
        "a file where the directory goes",
    )
    .unwrap();

    let signed = signed_answer(&alice, &key, "r-1", "a");
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );
    assert_eq!(
        memory.lock().unwrap().applied.len(),
        1,
        "the runtime took it"
    );
    assert_eq!(
        accept(&alice, signed).await.unwrap(),
        Accepted::Duplicate,
        "and its id is kept, so a sender's retry is not applied again"
    );
}

#[test]
fn a_keep_of_no_days_or_of_more_than_ten_years_stops_the_node_and_names_the_setting() {
    for days in [0, 3651] {
        let dir = tempfile::tempdir().unwrap();
        let data = agency_adapters::files::DataDir::new(dir.path().join("node"));
        data.create_key().unwrap();
        let account = agency_core::config::Account {
            id: id("alice"),
            label: "ALICE".into(),
        };
        let mut config = agency_core::config::NodeConfig::new(
            "http://127.0.0.1:1",
            "127.0.0.1:1",
            account,
            "scrum",
        );
        config.audit.keep_days = days;
        agency_core::ports::ConfigStore::save_config(&data, &config).unwrap();
        let error = match agency_node::open(data, agency_node::Overrides::default()) {
            Ok(_) => panic!("the node started with keepDays {days}"),
            Err(error) => error,
        };
        assert_eq!(error.to_string(), "audit.keepDays must be 1 to 3650");
    }
}

#[tokio::test]
async fn a_line_with_a_field_this_release_does_not_know_is_still_read() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    accept(&alice, signed_answer(&alice, &key, "r-1", "a"))
        .await
        .unwrap();
    let file = team_dir(&alice).join(&day_files(&alice)[0]);
    let mut line: Value =
        serde_json::from_str(std::fs::read_to_string(&file).unwrap().trim()).unwrap();
    line["fieldOfALaterRelease"] = Value::from("kept");
    std::fs::write(&file, format!("{line}\n")).unwrap();

    let read = agency_core::applied_decisions::applied_decisions(
        &alice.node,
        &id("acme"),
        &id("app"),
        &agency_core::applied_decisions::RecordQuery::all(None),
    )
    .unwrap();
    assert_eq!(
        read.entries.len(),
        1,
        "a record written by a later release stays readable"
    );
    assert_eq!(read.entries[0].target, "r-1");
}

/// The lines the node serves for acme/app, as `applied_decisions` answers them.
fn served(running: &Running) -> Vec<String> {
    applied_decisions(
        &running.node,
        &id("acme"),
        &id("app"),
        &RecordQuery::all(None),
    )
    .unwrap()
    .entries
    .into_iter()
    .map(|line| line.target)
    .collect()
}

/// What `agency decisions --json` prints for acme/app on the node's data directory, one line each. The command
/// reads the clock of the system, which is later than any day these tests write on.
fn printed_by_the_command(running: &Running) -> Vec<String> {
    let output = common::agency_in(&running.data_dir())
        .args(["decisions", "--org", "acme", "--team", "app", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn a_day_past_keep_days_is_not_served_even_when_nothing_was_written_since() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| {
            config.audit.keep_days = 1;
            config.audit.keep_text = true;
        })
        .unwrap();
    let key = common::hardware_device(&alice).await;
    accept(&alice, with_words(&alice, &key)).await.unwrap();
    assert_eq!(served(&alice), ["r-1"]);

    alice.clock.advance(Duration::days(3));

    assert!(served(&alice).is_empty(), "the node serves nothing of it");
    assert_eq!(
        printed_by_the_command(&alice),
        Vec::<String>::new(),
        "and neither does the command"
    );
    assert_eq!(day_files(&alice).len(), 1, "the file waits for the pass");
}

#[tokio::test]
async fn the_day_on_the_edge_of_keep_days_is_served_and_the_day_before_it_is_not() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.audit.keep_days = 3)
        .unwrap();
    let key = device(&alice).await;
    accept(&alice, signed_answer(&alice, &key, "r-1", "a"))
        .await
        .unwrap(); // 2026-11-24

    alice.clock.advance(Duration::days(3));
    assert_eq!(served(&alice), ["r-1"], "three days ago is kept");

    alice.clock.advance(Duration::days(1));
    assert!(served(&alice).is_empty(), "four days ago is not");
}

/// Waits for what the node's own schedule does, up to ten seconds.
async fn until(mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the node did not do it within ten seconds");
}

#[tokio::test]
async fn a_node_that_starts_drops_the_old_days_of_a_team_that_gets_no_new_decision() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| {
            config.audit.keep_days = 1;
            config.audit.keep_text = true;
        })
        .unwrap();
    let key = common::hardware_device(&alice).await;
    accept(&alice, with_words(&alice, &key)).await.unwrap();
    alice.clock.advance(Duration::days(3));
    assert_eq!(day_files(&alice).len(), 1);

    agency_node::background::start(
        alice.node.clone(),
        alice.logger(),
        agency_node::background::Schedule::default(),
    );

    until(|| day_files(&alice).is_empty()).await;
}

#[tokio::test]
async fn the_pass_drops_the_old_days_of_a_team_the_node_no_longer_runs_and_keeps_the_rest() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.audit.keep_days = 3)
        .unwrap();
    let key = device(&alice).await;
    accept(&alice, signed_answer(&alice, &key, "r-1", "a"))
        .await
        .unwrap(); // 2026-11-24
    alice.clock.advance(Duration::days(3));
    accept(&alice, prioritize(&alice, &key, 201)).await.unwrap(); // 2026-11-27
    alice.clock.advance(Duration::days(1)); // 2026-11-28: the first day is four days ago
    alice
        .node
        .update_config(|config| config.teams.retain(|one| one.team != id("app")))
        .unwrap();
    assert_eq!(day_files(&alice), ["2026-11-24.jsonl", "2026-11-27.jsonl"]);

    agency_node::background::prune_audit(alice.node.clone(), alice.logger()).await;

    assert_eq!(
        day_files(&alice),
        ["2026-11-27.jsonl"],
        "the team's old day is gone, and the day within keepDays stays"
    );
}

#[tokio::test]
async fn turning_keep_text_off_leaves_the_text_already_written_until_its_day_is_dropped() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.audit.keep_text = true)
        .unwrap();
    let key = common::hardware_device(&alice).await;
    accept(&alice, with_words(&alice, &key)).await.unwrap();
    alice
        .node
        .update_config(|config| config.audit.keep_text = false)
        .unwrap();
    alice.clock.advance(Duration::days(1));
    accept(&alice, prioritize(&alice, &key, 201)).await.unwrap();

    let written = lines(&alice);
    assert_eq!(written[0]["text"], "Ship it.", "the earlier day keeps it");
    assert!(written[1].get("text").is_none() && written[1].get("choice").is_none());
}

#[tokio::test]
async fn a_pass_that_cannot_drop_a_day_says_so_in_the_log_and_leaves_the_day_for_the_next() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.audit.keep_days = 1)
        .unwrap();
    let key = device(&alice).await;
    accept(&alice, signed_answer(&alice, &key, "r-1", "a"))
        .await
        .unwrap();
    alice.clock.advance(Duration::days(3));
    // A directory in the day file's place: a delete of it fails for anyone, root included.
    let day = team_dir(&alice).join(&day_files(&alice)[0]);
    std::fs::remove_file(&day).unwrap();
    std::fs::create_dir(&day).unwrap();

    agency_node::background::prune_audit(alice.node.clone(), alice.logger()).await;

    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    assert!(
        log.contains("dropping the old days of the decision record failed"),
        "{log}"
    );
    assert_eq!(
        day_files(&alice).len(),
        1,
        "the day waits for the next pass"
    );
}
