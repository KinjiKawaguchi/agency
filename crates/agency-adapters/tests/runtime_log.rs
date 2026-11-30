//! What the node's log says of a team's runtime: a command that is not found, and a runtime that starts
//! failing, fails another way, or answers again.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::ports::TeamRuntime;
use agency_proto::prioritize::PriorityChoice;
use common::*;

#[tokio::test]
async fn the_log_says_what_to_do_when_a_command_of_the_runtime_is_not_found() {
    let fake = Fake::new();
    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let written = lines.clone();
    let runtimes = CommandRuntime::with_log(Box::new(move |line| {
        written.lock().unwrap().push(line.into())
    }))
    .keeping(std::time::Duration::ZERO, std::time::Duration::ZERO)
    .serving_stale_for(std::time::Duration::ZERO);
    let team = fake.team("app");
    let logged = || std::mem::take(&mut *lines.lock().unwrap());
    runtimes.view(&team).await.unwrap();
    logged();

    // The runtime runs, and the command it runs is not on its PATH (what the scrum harness says).
    fake.answer(
        "view",
        r#"{"error":{"status":503,"message":"spawnSync gh ENOENT"}}"#,
        0,
    );
    for _ in 0..3 {
        assert!(runtimes.view(&team).await.is_err());
    }
    let missing = logged();
    assert_eq!(
        missing.len(),
        2,
        "the failure and what to do, once and not on every call: {missing:?}"
    );
    assert_eq!(
        missing[0],
        "agency: team acme/app: the team runtime fails: spawnSync gh ENOENT"
    );
    assert!(
        missing[1].starts_with("agency: team acme/app: a command the team runtime runs was not found: put its directory on the PATH of the launchd agent or the systemd unit"),
        "{missing:?}"
    );

    // Another failure is logged as before, with no advice about the PATH.
    fake.answer(
        "view",
        r#"{"error":{"status":503,"message":"the board is locked"}}"#,
        0,
    );
    assert!(runtimes.view(&team).await.is_err());
    assert_eq!(
        logged(),
        ["agency: team acme/app: the team runtime fails: the board is locked"]
    );

    // The runtime's own command is not there.
    let gone = HostedTeam::new(
        id("acme"),
        id("gone"),
        id("alice"),
        RuntimeCommand::of(vec!["/nonexistent/runtime".into()]),
    );
    assert!(runtimes.view(&gone).await.is_err());
    let own = logged();
    assert_eq!(own.len(), 2, "{own:?}");
    assert!(
        own[0].contains("cannot start the team runtime: No such file or directory"),
        "{own:?}"
    );
    assert!(
        own[1].contains("a command the team runtime runs was not found"),
        "{own:?}"
    );
}

#[tokio::test]
async fn the_log_says_when_a_runtime_starts_failing_fails_differently_and_answers_again() {
    let fake = Fake::new();
    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let written = lines.clone();
    // Nothing is reused here, so each call runs the command and its outcome is seen.
    let runtimes = CommandRuntime::with_log(Box::new(move |line| {
        written.lock().unwrap().push(line.into())
    }))
    .keeping(std::time::Duration::ZERO, std::time::Duration::ZERO)
    .serving_stale_for(std::time::Duration::ZERO);
    let team = fake.team("app");
    let logged = || std::mem::take(&mut *lines.lock().unwrap());

    runtimes.view(&team).await.unwrap();
    assert_eq!(
        logged(),
        Vec::<String>::new(),
        "a runtime that answers is not logged"
    );

    fake.answer("view", "not json", 1);
    for _ in 0..3 {
        assert!(runtimes.view(&team).await.is_err());
    }
    let failing = logged();
    assert_eq!(
        failing.len(),
        1,
        "logged once, not on every call: {failing:?}"
    );
    assert!(
        failing[0].starts_with("agency: team acme/app: the team runtime fails: the team runtime did not write an agency-runtime/1 response"),
        "{failing:?}"
    );

    fake.answer(
        "view",
        r#"{"error":{"status":503,"message":"the board is locked"}}"#,
        1,
    );
    assert!(runtimes.view(&team).await.is_err());
    assert_eq!(
        logged(),
        ["agency: team acme/app: the team runtime fails: the board is locked"],
        "a different failure is logged"
    );

    // A decision starts a refresh of the view in the background, so the view answers here: the refresh
    // is not what this part is about, and it is given time to finish before the next step.
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake.answer(
        "decide",
        r#"{"error":{"status":404,"message":"no such request"}}"#,
        1,
    );
    assert!(runtimes.decide(&team, decision("")).await.is_err());
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(
        logged(),
        ["agency: team acme/app: the team runtime answers again"],
        "a refusal (4xx) is an answer"
    );
    assert!(runtimes.decide(&team, decision("")).await.is_err());
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(logged(), Vec::<String>::new(), "and is never logged itself");

    fake.answer("view", "not json", 1);
    assert!(runtimes.view(&team).await.is_err());
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    runtimes.view(&team).await.unwrap();
    runtimes.view(&team).await.unwrap();
    let recovered = logged();
    assert_eq!(recovered.len(), 2, "{recovered:?}");
    assert_eq!(
        recovered[1],
        "agency: team acme/app: the team runtime answers again"
    );

    let other = fake.team("web");
    fake.answer("view", "not json", 1);
    assert!(runtimes.view(&other).await.is_err());
    assert!(runtimes.view(&team).await.is_err());
    assert_eq!(logged().len(), 2, "each team has its own state");
}

fn logging_runtime() -> (
    CommandRuntime,
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
) {
    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let written = lines.clone();
    // Nothing is reused here, so each call runs the command and its outcome is seen.
    let runtimes = CommandRuntime::with_log(Box::new(move |line| {
        written.lock().unwrap().push(line.into())
    }))
    .keeping(std::time::Duration::ZERO, std::time::Duration::ZERO)
    .serving_stale_for(std::time::Duration::ZERO);
    (runtimes, lines)
}

const LOCKED: &str = r#"{"error":{"status":503,"message":"the board is locked"}}"#;

#[tokio::test]
async fn an_op_the_runtime_does_not_list_says_nothing_of_how_the_team_is_doing() {
    let fake = Fake::new();
    let (runtimes, lines) = logging_runtime();
    let team = fake.team("app");
    let logged = || std::mem::take(&mut *lines.lock().unwrap());
    runtimes.view(&team).await.unwrap();
    fake.answer("view", LOCKED, 0);
    assert!(runtimes.view(&team).await.is_err());
    assert_eq!(
        logged(),
        ["agency: team acme/app: the team runtime fails: the board is locked"]
    );

    // The runtime lists none of these ops, so no command runs for them: each is a 404 made up here.
    let since = agency_proto::Timestamp::parse("2026-11-24T11:00:00Z").unwrap();
    let refusals = [
        runtimes.activity(&team, &since, 10).await.err(),
        runtimes.token_usage(&team, 7).await.err(),
        runtimes.participant_metrics(&team, 7, 0).await.err(),
        runtimes.tickets(&team).await.err(),
        runtimes
            .prioritize(&team, "app#12", PriorityChoice::High, &id("alice"), None)
            .await
            .err(),
        runtimes.conversation(&team, None, 10, 0).await.err(),
    ];
    for refusal in refusals {
        assert_eq!(
            refusal.expect("an op that is not listed is refused").status,
            404
        );
    }
    assert_eq!(
        logged(),
        Vec::<String>::new(),
        "no line: the team does not work again because nothing ran"
    );

    // Still failing as before: the failure was kept, so the same one is not logged again.
    assert!(runtimes.view(&team).await.is_err());
    assert_eq!(logged(), Vec::<String>::new(), "the failure stays recorded");

    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    runtimes.view(&team).await.unwrap();
    assert_eq!(
        logged(),
        ["agency: team acme/app: the team runtime answers again"]
    );
}

#[tokio::test]
async fn an_op_that_ran_the_command_still_says_how_the_team_is_doing() {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","activity","tokenUsage","participantMetrics","tickets"],"label":"App"}}"#,
        0,
    );
    fake.answer("activity", &format!(r#"{{"result":{ACTIVITY}}}"#), 0);
    fake.answer("tokenUsage", &format!(r#"{{"result":{USAGE}}}"#), 0);
    fake.answer(
        "participantMetrics",
        &format!(r#"{{"result":{PARTICIPANTS}}}"#),
        0,
    );
    fake.answer("tickets", &format!(r#"{{"result":{TICKETS}}}"#), 0);
    let (runtimes, lines) = logging_runtime();
    let team = fake.team("app");
    let logged = || std::mem::take(&mut *lines.lock().unwrap());
    let since = agency_proto::Timestamp::parse("2026-11-24T11:00:00Z").unwrap();
    runtimes.view(&team).await.unwrap();

    for read in 0..4 {
        fake.answer("view", LOCKED, 0);
        assert!(runtimes.view(&team).await.is_err());
        assert_eq!(logged().len(), 1, "read {read}: the failure is logged");
        match read {
            0 => drop(runtimes.activity(&team, &since, 10).await.unwrap()),
            1 => drop(runtimes.token_usage(&team, 7).await.unwrap()),
            2 => drop(runtimes.participant_metrics(&team, 7, 0).await.unwrap()),
            _ => drop(runtimes.tickets(&team).await.unwrap()),
        }
        assert_eq!(
            logged(),
            ["agency: team acme/app: the team runtime answers again"],
            "read {read}: it ran the command and the command answered"
        );
    }
}

#[tokio::test]
async fn a_describe_that_fails_is_logged_as_a_run_of_the_command() {
    let fake = Fake::new();
    fake.answer("describe", LOCKED, 0);
    let (runtimes, lines) = logging_runtime();
    let team = fake.team("app");
    let since = agency_proto::Timestamp::parse("2026-11-24T11:00:00Z").unwrap();
    assert!(runtimes.activity(&team, &since, 10).await.is_err());
    assert_eq!(
        std::mem::take(&mut *lines.lock().unwrap()),
        ["agency: team acme/app: the team runtime fails: the board is locked"]
    );
}

#[tokio::test]
async fn a_priority_that_the_command_refuses_with_a_failure_is_logged() {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets","prioritize"],"label":"App"}}"#,
        0,
    );
    fake.answer("prioritize", LOCKED, 0);
    let (runtimes, lines) = logging_runtime();
    let team = fake.team("app");
    let high = PriorityChoice::High;
    let sent = runtimes
        .prioritize(&team, "app#12", high, &id("alice"), None)
        .await;
    assert!(sent.is_err());
    assert_eq!(
        std::mem::take(&mut *lines.lock().unwrap()),
        ["agency: team acme/app: the team runtime fails: the board is locked"]
    );
}

#[tokio::test]
async fn an_explanation_that_does_not_fit_is_left_out_and_said_once_in_the_log() {
    let fake = Fake::new();
    let (runtimes, lines) = logging_runtime();
    let team = fake.team("app");
    let mut view: serde_json::Value = serde_json::from_str(SAMPLE).unwrap();
    let mut request: serde_json::Value = serde_json::from_str(include_str!(
        "../../../testdata/request-explanation.sample.json"
    ))
    .unwrap();
    request["id"] = "r-bad".into();
    request["context"] = "Another text.".into();
    view["requests"].as_array_mut().unwrap().push(request);
    fake.answer("view", &format!(r#"{{"result":{view}}}"#), 0);

    for _ in 0..3 {
        let read = runtimes.view(&team).await.unwrap();
        let bad = read.requests.iter().find(|one| one.id == "r-bad").unwrap();
        assert_eq!(
            bad.explanation, None,
            "the request stays, without its explanation"
        );
        assert_eq!(bad.context, "Another text.");
        assert!(
            read.requests.len() > 1,
            "the rest of the team's view is there"
        );
    }
    let said = std::mem::take(&mut *lines.lock().unwrap());
    assert_eq!(said.len(), 1, "once and not on every read: {said:?}");
    assert!(
        said[0]
            .starts_with("agency: team acme/app: the explanation of request r-bad was left out: "),
        "{said:?}"
    );
    assert!(!said[0].contains("Another text"), "{said:?}");
}
