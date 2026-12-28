//! A broken rule's `request` through the team's runtime ("`request`" of "When a rule breaks" in docs/protocol.md;
//! agency#3449), against the memory runtime's record of the node's writes: the runtime is described afresh right before
//! each `ask`, and no call is made when that fails; a request is filed from `rules` under a `writeId` when the runtime
//! lists it; a call that got no answer is made again with the same key, the same words and the same first call, also
//! when the resend did not run; a 429 draws a new key; and a request whose breaking ended is closed with its note.
mod common;

use agency_adapters::memory::{NodeWriteCall, NodeWriteSent};
use agency_core::ports::NodeWriteError;
use agency_proto::runtime::{Describe, RuntimeError};
use common::guests::Runtime;
use common::plugin_reads::*;
use common::Running;
use serde_json::{json, Value};

/// The reserved name the node files and closes its requests from, and the note of its close (docs/protocol.md).
const FROM: &str = "rules";
const CLOSE_NOTE: &str = "The rule is kept again.";

fn description(with_key: bool) -> Describe {
    serde_json::from_value(json!({
        "runtimes": ["agency-runtime/1"],
        "ops": ["describe", "ask", "close"],
        "label": "App",
        "features": if with_key { vec!["writeId"] } else { vec![] },
    }))
    .unwrap()
}

fn error(status: u16) -> RuntimeError {
    RuntimeError {
        status,
        message: "no".into(),
    }
}

/// `deps` attached to `app`, its `onBroken` naming `request` as a node that takes it keeps it, and a runtime described
/// as `with_key` says. The first read finds the rule broken.
async fn asking(with_key: bool) -> (Running, tempfile::TempDir, Runtime) {
    let (alice, dir, runtime) = with_plugin_and_runtime(deps).await;
    runtime.lock().unwrap().node_writes.description = Some(Ok(description(with_key)));
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    let path = alice.data_dir().join("plugins/state.json");
    let mut state: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    state["attachments"][0]["onBroken"] = json!(["mark", "request"]);
    std::fs::write(&path, state.to_string()).unwrap();
    (alice, dir, runtime)
}

fn calls(runtime: &Runtime) -> Vec<NodeWriteCall> {
    runtime.lock().unwrap().node_writes.calls.clone()
}

fn described_now(runtime: &Runtime) -> u32 {
    runtime.lock().unwrap().node_writes.described_now
}

fn script(runtime: &Runtime, outcome: Result<String, NodeWriteError>) {
    runtime
        .lock()
        .unwrap()
        .node_writes
        .outcomes
        .push_back(outcome);
}

fn record(alice: &Running) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(alice.data_dir().join("rule-breakings.json")).unwrap(),
    )
    .unwrap()
}

fn request_step(alice: &Running) -> Value {
    record(alice)["open"][0]["request"].clone()
}

/// The key each call was sent under, as text.
fn keys(runtime: &Runtime) -> Vec<Option<String>> {
    calls(runtime)
        .iter()
        .map(|one| one.write_id.as_ref().map(|key| key.as_str().to_owned()))
        .collect()
}

#[tokio::test]
async fn a_due_request_is_described_right_before_it_is_asked_and_filed_from_rules_under_a_key() {
    let (alice, _dir, runtime) = asking(true).await;
    alice.read_plugins().await;
    let made = calls(&runtime);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].from, FROM);
    assert!(made[0].write_id.is_some(), "the runtime lists writeId");
    let NodeWriteSent::Ask(ask) = &made[0].sent else {
        panic!("{made:?}");
    };
    assert_eq!(
        ask.to.as_deref(),
        Some("owner"),
        "asked of the account by its runtime name"
    );
    assert_eq!(described_now(&runtime), 1, "described afresh for the call");
    assert_eq!(request_step(&alice), json!({ "step": "done" }));
    assert_eq!(record(&alice)["requests"][0]["id"], "n-1");
    // Filed: another read neither describes nor asks again.
    later(&alice, 300);
    runtime
        .lock()
        .unwrap()
        .requests
        .push(("n-1".into(), "Filed".into()));
    alice.read_plugins().await;
    assert_eq!((calls(&runtime).len(), described_now(&runtime)), (1, 1));
}

#[tokio::test]
async fn a_runtime_that_cannot_be_described_now_is_not_called_and_the_request_waits() {
    let (alice, _dir, runtime) = asking(true).await;
    runtime.lock().unwrap().node_writes.description = Some(Err(error(503)));
    alice.read_plugins().await;
    assert_eq!(described_now(&runtime), 1);
    assert!(
        calls(&runtime).is_empty(),
        "no call after a failed describe"
    );
    assert_eq!(
        request_step(&alice),
        json!({ "step": "waiting" }),
        "nothing claimed"
    );
    runtime.lock().unwrap().node_writes.description = Some(Ok(description(true)));
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!((calls(&runtime).len(), described_now(&runtime)), (1, 2));
}

#[tokio::test]
async fn a_resend_that_did_not_run_keeps_the_key_words_and_first_call_of_the_attempt() {
    let (alice, _dir, runtime) = asking(true).await;
    script(&runtime, Err(NodeWriteError::NoAnswer));
    alice.read_plugins().await;
    let first = request_step(&alice);
    assert_eq!(first["step"], "claimed", "{first}");
    assert!(first["retryAt"].is_string(), "{first}");
    script(&runtime, Err(NodeWriteError::NotRun(error(503))));
    later(&alice, 16 * 60);
    alice.read_plugins().await;
    let after = request_step(&alice);
    for field in ["writeId", "firstCallAt", "words"] {
        assert_eq!(after[field], first[field], "{field}: {after}");
    }
    later(&alice, 16 * 60);
    alice.read_plugins().await;
    let sent = keys(&runtime);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(
        sent.iter().all(|key| key == &sent[0] && key.is_some()),
        "{sent:?}"
    );
    assert_eq!(request_step(&alice), json!({ "step": "done" }));
    assert_eq!(described_now(&runtime), 3, "described before each call");
}

#[tokio::test]
async fn a_429_draws_a_new_key_for_the_next_call() {
    let (alice, _dir, runtime) = asking(true).await;
    script(&runtime, Err(NodeWriteError::Answered(error(429))));
    alice.read_plugins().await;
    later(&alice, 16 * 60);
    alice.read_plugins().await;
    let sent = keys(&runtime);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(
        sent[0].is_some() && sent[1].is_some() && sent[0] != sent[1],
        "{sent:?}"
    );
}

#[tokio::test]
async fn a_filed_request_whose_rule_is_kept_again_is_closed_from_rules_with_the_note() {
    let (alice, dir, runtime) = asking(true).await;
    alice.read_plugins().await;
    runtime
        .lock()
        .unwrap()
        .requests
        .push(("n-1".into(), "Filed".into()));
    let kept = json!({ "parts": [{ "type": "text", "text": "read" }], "measures": [{ "id": "critical", "value": "0" }] });
    std::fs::write(dir.path().join("answer.json"), kept.to_string()).unwrap();
    later(&alice, 300);
    alice.read_plugins().await;
    let made = calls(&runtime);
    assert_eq!(made.len(), 2, "{made:?}");
    assert_eq!(made[1].from, FROM);
    let NodeWriteSent::Close(close) = &made[1].sent else {
        panic!("{made:?}");
    };
    assert_eq!(close.request, "n-1");
    assert_eq!(close.note.as_deref(), Some(CLOSE_NOTE));
}

/// A team whose view already has a participant named `rules` is not asked: the request waits for the owner to rename
/// them, and is asked at the first read after.
#[tokio::test]
async fn a_team_with_a_participant_named_rules_is_not_asked_and_the_request_waits() {
    let (alice, _dir, runtime) = asking(true).await;
    runtime
        .lock()
        .unwrap()
        .people
        .push(common::talk::agent(FROM));
    alice.read_plugins().await;
    assert!(calls(&runtime).is_empty(), "{:?}", calls(&runtime));
    assert_eq!(
        request_step(&alice),
        json!({ "step": "waiting" }),
        "nothing claimed"
    );
    runtime.lock().unwrap().people.clear();
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(calls(&runtime).len(), 1);
}

/// A request is let go only by its own team's view: another team of the org whose view cannot be read keeps its own
/// requests waiting, never those of a team whose view no longer lists them.
#[tokio::test]
async fn a_request_is_let_go_by_its_own_teams_view_whatever_another_team_of_the_org_answers() {
    let (alice, _dir, _runtime) = asking(true).await;
    alice.read_plugins().await;
    let path = alice.data_dir().join("rule-breakings.json");
    let mut kept = record(&alice);
    let mut other = kept["requests"][0].clone();
    assert_eq!(other["id"], "n-1", "{kept}");
    other["id"] = json!("n-9");
    other["rule"]["unit"] = json!("web");
    kept["requests"].as_array_mut().unwrap().push(other);
    std::fs::write(&path, kept.to_string()).unwrap();
    // acme/app's view lists no request; acme/web is no team of this node, so its view is not known.
    later(&alice, 300);
    alice.read_plugins().await;
    let ids: Vec<Value> = record(&alice)["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].clone())
        .collect();
    assert_eq!(ids, vec![json!("n-9")]);
}

/// A runtime whose fresh description does not list both `ask` and `close` is never asked: the request is given up for
/// this breaking, and a later read does not ask either.
#[tokio::test]
async fn a_runtime_that_does_not_list_both_ask_and_close_is_never_asked() {
    for ops in [["describe", "ask"], ["describe", "close"]] {
        let (alice, _dir, runtime) = asking(true).await;
        let mut lacking = description(true);
        lacking.ops = ops.iter().map(|op| op.to_string()).collect();
        runtime.lock().unwrap().node_writes.description = Some(Ok(lacking));
        alice.read_plugins().await;
        assert!(calls(&runtime).is_empty(), "{ops:?}: {:?}", calls(&runtime));
        assert_ne!(
            request_step(&alice),
            json!({ "step": "waiting" }),
            "{ops:?}: given up"
        );
        later(&alice, 300);
        alice.read_plugins().await;
        assert!(calls(&runtime).is_empty(), "{ops:?}");
    }
}

/// A definition that gives the name `rules` to a member (as its id or its account), a seat, an external party or an
/// agent takes the name from the node: nothing is filed under it. Each case checks that the definition still loads,
/// since one that does not is also taken to name it.
#[tokio::test]
async fn an_org_that_gives_the_name_rules_to_anyone_is_not_asked() {
    // What each case gives the name to, in the definition's body.
    type Give = fn(&mut Value);
    let cases: [(&str, Give); 5] = [
        ("a member's account", |body| {
            let people = body["people"]
                .as_array_mut()
                .expect("the definition's people");
            let mut named = people[0].clone();
            named["account"] = json!(FROM);
            people.push(named);
        }),
        ("a member's id", |body| {
            let people = body["people"]
                .as_array_mut()
                .expect("the definition's people");
            let mut named = people[0].clone();
            named["id"] = json!(FROM);
            people.push(named);
        }),
        ("a seat's id", |body| {
            body["seats"] = json!([{ "id": FROM, "label": "Rules" }]);
        }),
        ("an external party's id", |body| {
            body["externals"] = json!([{ "id": FROM, "label": "Rules", "relays": ["alice"] }]);
        }),
        ("an agent's id", |body| {
            let agent = json!({ "id": FROM, "label": "Rules", "unit": "app" });
            match body["agents"].as_array_mut() {
                Some(agents) => agents.push(agent),
                None => body["agents"] = json!([agent]),
            }
        }),
    ];
    for (case, give) in cases {
        let (alice, _dir, runtime) = asking(true).await;
        let path = alice.data_dir().join("orgs/acme.json");
        let mut definition: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        give(&mut definition["body"]);
        std::fs::write(&path, definition.to_string()).unwrap();
        let loaded = alice.node.store().load_org_shared(&common::id("acme"));
        assert!(
            matches!(loaded, Ok(Some(_))),
            "{case}: the definition loads"
        );
        alice.read_plugins().await;
        assert!(calls(&runtime).is_empty(), "{case}: {:?}", calls(&runtime));
        assert_ne!(
            request_step(&alice),
            json!({ "step": "waiting" }),
            "{case}: given up"
        );
    }
}

/// The node's log lines of this rule's request.
fn request_lines(alice: &Running) -> Vec<String> {
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap_or_default();
    log.lines()
        .filter(|line| line.contains("rule acme/app/") && line.contains(": request "))
        .map(str::to_owned)
        .collect()
}

/// What happens to a request is logged: filed, and given up with the refusal the checks stand for.
#[tokio::test]
async fn a_filed_request_and_one_given_up_are_logged() {
    let (alice, _dir, _runtime) = asking(true).await;
    alice.read_plugins().await;
    let lines = request_lines(&alice);
    assert!(
        lines.iter().any(|line| line.contains(": request filed")),
        "{lines:?}"
    );
    let (bob, _dir, runtime) = asking(true).await;
    let mut lacking = description(true);
    lacking.ops = vec!["describe".into(), "ask".into()];
    runtime.lock().unwrap().node_writes.description = Some(Ok(lacking));
    bob.read_plugins().await;
    let lines = request_lines(&bob);
    assert!(
        lines
            .iter()
            .any(|line| line.contains(": request refused: 404")),
        "{lines:?}"
    );
}

/// A request's words name the unit by its label in the org's definition, not by its id.
#[tokio::test]
async fn the_words_name_the_unit_by_its_label_in_the_definition() {
    let (alice, _dir, runtime) = asking(true).await;
    let path = alice.data_dir().join("orgs/acme.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut definition: Value = serde_json::from_str(&text).unwrap();
    let mut labelled = false;
    relabel(&mut definition, &mut labelled);
    assert!(labelled, "the definition has the unit app: {text}");
    std::fs::write(&path, definition.to_string()).unwrap();
    alice.read_plugins().await;
    let made = calls(&runtime);
    let NodeWriteSent::Ask(ask) = &made.first().expect("asked").sent else {
        panic!("{made:?}");
    };
    let sent = serde_json::to_string(ask).unwrap();
    assert!(sent.contains("Storefront"), "{sent}");
}

/// Gives the unit `app` the label `Storefront`, wherever the definition keeps its units.
fn relabel(value: &mut Value, labelled: &mut bool) {
    match value {
        Value::Object(map) => {
            if map.get("id") == Some(&json!("app")) && map.contains_key("label") {
                map.insert("label".into(), json!("Storefront"));
                *labelled = true;
            }
            map.values_mut().for_each(|one| relabel(one, labelled));
        }
        Value::Array(list) => list.iter_mut().for_each(|one| relabel(one, labelled)),
        _ => {}
    }
}

/// A call that got no answer is not made again to a runtime that, described afresh, no longer lists `writeId`: the
/// attempt is taken, and the log says it was lost.
#[tokio::test]
async fn a_resend_to_a_runtime_that_no_longer_lists_write_id_is_not_made_and_is_logged_lost() {
    let (alice, _dir, runtime) = asking(true).await;
    script(&runtime, Err(NodeWriteError::NoAnswer));
    alice.read_plugins().await;
    assert_eq!(request_step(&alice)["step"], "claimed");
    runtime.lock().unwrap().node_writes.description = Some(Ok(description(false)));
    later(&alice, 16 * 60);
    alice.read_plugins().await;
    assert_eq!(calls(&runtime).len(), 1, "{:?}", calls(&runtime));
    assert_ne!(
        request_step(&alice)["step"],
        "claimed",
        "{}",
        request_step(&alice)
    );
    let lines = request_lines(&alice);
    assert!(
        lines.iter().any(|line| line.contains(": request lost")),
        "{lines:?}"
    );
}

/// A claimed request whose runtime can no longer be asked ends with its claim: it is not left claimed, which would
/// hold it as a call in flight.
#[tokio::test]
async fn a_claimed_request_whose_runtime_can_no_longer_be_asked_ends() {
    let (alice, _dir, runtime) = asking(true).await;
    script(&runtime, Err(NodeWriteError::NoAnswer));
    alice.read_plugins().await;
    assert_eq!(request_step(&alice)["step"], "claimed");
    let mut lacking = description(true);
    lacking.ops = vec!["describe".into(), "ask".into()];
    runtime.lock().unwrap().node_writes.description = Some(Ok(lacking));
    later(&alice, 16 * 60);
    alice.read_plugins().await;
    assert_eq!(calls(&runtime).len(), 1);
    assert_ne!(
        request_step(&alice)["step"],
        "claimed",
        "{}",
        request_step(&alice)
    );
}

/// A request is the reader's when its `to` is their runtime name in the team (`viewer`): an owner the team also maps in
/// `people` is asked by that name, so that the request is theirs in their views.
#[tokio::test]
async fn an_owner_the_team_also_names_in_people_is_asked_by_that_name() {
    let (alice, _dir, runtime) = asking(true).await;
    let account = alice.node.account();
    alice
        .node
        .update_config(|config| {
            for team in config.teams.iter_mut() {
                if team.org.as_str() == "acme" && team.team.as_str() == "app" {
                    let mut people = team.people.clone();
                    people.insert("lead".to_owned(), account.clone());
                    *team = team.clone().with_people(people);
                }
            }
        })
        .unwrap();
    alice.read_plugins().await;
    let made = calls(&runtime);
    let NodeWriteSent::Ask(ask) = &made.first().expect("asked").sent else {
        panic!("{made:?}");
    };
    assert_eq!(ask.to.as_deref(), Some("lead"), "{made:?}");
}

/// An attachment that names `request` is checked against the runtime it would file in: one that does not list `ask`
/// and `close` is refused naming it, and one that lists both takes it.
#[tokio::test]
async fn an_attachment_that_names_request_is_taken_only_where_the_runtime_lists_ask_and_close() {
    let (alice, _dir, runtime) = with_plugin_and_runtime(deps).await;
    let body = json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark", "request"] });
    let mut lacking = description(true);
    lacking.ops = vec!["describe".into(), "ask".into()];
    runtime.lock().unwrap().node_writes.description = Some(Ok(lacking));
    let (status, answer) =
        common::plugins::owner(&alice, reqwest::Method::PUT, ATTACHED, Some(body.clone())).await;
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer.to_string().contains("does not list ask and close"),
        "{answer}"
    );
    runtime.lock().unwrap().node_writes.description = Some(Ok(description(true)));
    let (status, answer) =
        common::plugins::owner(&alice, reqwest::Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 200, "{answer}");
}
