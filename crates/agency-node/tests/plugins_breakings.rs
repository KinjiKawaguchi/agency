//! What the reads and the attachments change in the record of broken rules ("When a rule breaks" in docs/protocol.md),
//! from real reads: a broken rule of an attachment that names an action opens a breaking, which a read that finds the
//! rule kept ends and an `unknown` read does not; taking the attachment away ends it; an attachment that names only
//! `mark` opens none; the record holds no word or figure of a read; a record that cannot be read is left as it is and
//! `agency status` says so. An attachment that names `request` is written to the plugin state as the node keeps it, since
//! `PUT` takes one only for a team whose runtime lists `ask` and `close`, which the memory runtime does not.
mod common;

use common::plugin_reads::*;
use common::plugins::owner;
use reqwest::Method;
use serde_json::{json, Value};

/// The plugin state of `alice` with `on_broken` as every attachment's `onBroken`.
fn name_actions(alice: &common::Running, on_broken: Value) {
    let path = alice.data_dir().join("plugins/state.json");
    let mut state: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for one in state["attachments"].as_array_mut().unwrap() {
        one["onBroken"] = on_broken.clone();
    }
    std::fs::write(&path, state.to_string()).unwrap();
}

/// The units of the open breakings.
fn open_units(alice: &common::Running) -> Vec<String> {
    let mut units: Vec<String> = open(alice)
        .iter()
        .map(|one| one["rule"]["unit"].as_str().unwrap().to_owned())
        .collect();
    units.sort();
    units
}

/// `deps` attached to `app` and to `product`, each naming `request`, and read once: both rules broken.
async fn broken_in_two() -> (common::Running, tempfile::TempDir) {
    let (alice, dir) = attached().await;
    let body = json!({ "settings": { "repos": ["acme/app"] }, "limits": [{ "rule": "critical", "limit": "0" }], "everySeconds": 300 });
    let (status, made) = owner(
        &alice,
        Method::PUT,
        "/api/orgs/acme/units/product/plugins/deps",
        Some(body),
    )
    .await;
    assert_eq!(status, 200, "{made}");
    name_actions(&alice, json!(["request"]));
    alice.read_plugins().await;
    assert_eq!(open_units(&alice), ["app", "product"]);
    (alice, dir)
}

fn record_path(alice: &common::Running) -> std::path::PathBuf {
    alice.data_dir().join("rule-breakings.json")
}

/// The record as the node wrote it; `null` when it wrote none.
fn record(alice: &common::Running) -> Value {
    std::fs::read_to_string(record_path(alice))
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or(Value::Null)
}

/// The open breakings of the record.
fn open(alice: &common::Running) -> Vec<Value> {
    record(alice)["open"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The answer the plugin gives from now on.
fn answer_with(dir: &std::path::Path, measures: Value) {
    let answer = json!({ "parts": [{ "type": "text", "text": "read" }], "measures": measures });
    std::fs::write(dir.join("answer.json"), answer.to_string()).unwrap();
}

/// `attached`, its attachment naming `request` too, and read once: the answer's 2 critical break the limit 0.
async fn broken() -> (common::Running, tempfile::TempDir) {
    let (alice, dir) = attached().await;
    name_actions(&alice, json!(["mark", "request"]));
    alice.read_plugins().await;
    (alice, dir)
}

#[tokio::test]
async fn a_broken_rule_whose_attachment_names_an_action_opens_a_breaking_that_a_kept_read_ends() {
    let (alice, dir) = broken().await;
    let breakings = open(&alice);
    assert_eq!(breakings.len(), 1, "{breakings:?}");
    assert_eq!(
        breakings[0]["rule"],
        json!({ "org": "acme", "unit": "app", "plugin": "deps", "rule": "critical" })
    );
    assert_eq!(breakings[0]["request"], json!({ "step": "waiting" }));
    assert!(breakings[0].get("notify").is_none(), "{breakings:?}");
    // Read again while still broken: the same breaking, from the same time.
    let started = breakings[0]["started"].clone();
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(open(&alice)[0]["started"], started);
    answer_with(dir.path(), json!([{ "id": "critical", "value": "0" }]));
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(open(&alice), Vec::<Value>::new(), "kept again, it ends");
}

#[tokio::test]
async fn a_read_with_no_measure_for_the_rule_ends_nothing_and_taking_the_attachment_away_ends_it() {
    let (alice, dir) = broken().await;
    answer_with(dir.path(), json!([]));
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(open(&alice).len(), 1, "unknown is never ok");
    let (status, answer) = owner(&alice, Method::DELETE, ATTACHED, None).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(open(&alice), Vec::<Value>::new());
}

#[tokio::test]
async fn an_attachment_that_names_only_mark_opens_no_breaking() {
    let (alice, _dir) = attached().await;
    alice.read_plugins().await;
    assert_eq!(
        record(&alice),
        Value::Null,
        "nothing changed, nothing written"
    );
}

#[tokio::test]
async fn the_record_holds_ids_and_times_and_no_word_or_figure_of_the_read() {
    let (alice, _dir) = broken().await;
    let text = std::fs::read_to_string(record_path(&alice)).unwrap();
    for word in [
        "Critical",
        "Deps",
        "Dependencies",
        "2 critical",
        "\"2\"",
        "acme/app",
        "count",
    ] {
        assert!(!text.contains(word), "{word} in {text}");
    }
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_left_as_it_is() {
    let (alice, _dir) = attached().await;
    name_actions(&alice, json!(["request"]));
    assert!(agency_node::store_files::unreadable_lines(&alice.node).is_empty());
    std::fs::write(record_path(&alice), "{ not json").unwrap();
    let lines = agency_node::store_files::unreadable_lines(&alice.node);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("record of broken rules") && lines[0].contains("rule-breakings.json"),
        "{lines:?}"
    );
    let path = record_path(&alice);
    assert!(!lines[0].contains(path.to_str().unwrap()), "{lines:?}");
    alice.read_plugins().await;
    let (status, answer) = owner(&alice, Method::DELETE, ATTACHED, None).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(
        std::fs::read_to_string(record_path(&alice)).unwrap(),
        "{ not json"
    );
}

#[tokio::test]
async fn taking_one_attachment_away_ends_its_breaking_and_no_other() {
    let (alice, _dir) = broken_in_two().await;
    let (status, answer) = owner(&alice, Method::DELETE, ATTACHED, None).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(open_units(&alice), ["product"]);
}

#[tokio::test]
async fn a_unit_the_definition_no_longer_names_ends_its_breaking_at_the_next_read() {
    let (alice, _dir) = broken_in_two().await;
    common::plugins::in_units(&alice, &[]);
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(open_units(&alice), ["product"]);
}

#[tokio::test]
async fn attaching_again_with_no_action_ends_the_breaking_at_the_attach() {
    let (alice, _dir) = broken().await;
    assert_eq!(open(&alice).len(), 1);
    let body = json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark"] });
    let (status, answer) = owner(&alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        open(&alice),
        Vec::<Value>::new(),
        "ended by the attach, before any read"
    );
}

/// `broken`, and `deps` attached in a second org, `beta`, with a breaking open there too, as a node that had both
/// would keep them; beta's definition is `definition`, or none. A read of acme's attachment then follows them both.
fn with_beta(alice: &common::Running, definition: Option<&str>) {
    let path = alice.data_dir().join("plugins/state.json");
    let mut state: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut attachment = state["attachments"][0].clone();
    attachment["org"] = json!("beta");
    state["attachments"]
        .as_array_mut()
        .unwrap()
        .push(attachment);
    std::fs::write(&path, state.to_string()).unwrap();
    let mut written = record(alice);
    let mut breaking = written["open"][0].clone();
    breaking["rule"]["org"] = json!("beta");
    written["open"].as_array_mut().unwrap().push(breaking);
    std::fs::write(record_path(alice), written.to_string()).unwrap();
    if let Some(text) = definition {
        std::fs::write(alice.data_dir().join("orgs/beta.json"), text).unwrap();
    }
}

/// The orgs of the open breakings.
fn open_orgs(alice: &common::Running) -> Vec<String> {
    let mut orgs: Vec<String> = open(alice)
        .iter()
        .map(|one| one["rule"]["org"].as_str().unwrap().to_owned())
        .collect();
    orgs.sort();
    orgs
}

#[tokio::test]
async fn a_definition_that_cannot_be_read_ends_no_breaking() {
    let (alice, _dir) = broken().await;
    with_beta(&alice, Some("not a definition"));
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(
        open_orgs(&alice),
        ["acme", "beta"],
        "whether beta still names the unit is not known"
    );
}

#[tokio::test]
async fn an_org_whose_definition_is_gone_names_no_unit_and_its_breakings_end() {
    let (alice, _dir) = broken().await;
    with_beta(&alice, None);
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(open_orgs(&alice), ["acme"]);
}

/// `broken`, and a request the node filed for the rule a minute before, which the team's view does not list.
async fn filed_and_gone() -> (common::Running, tempfile::TempDir) {
    let (alice, dir) = broken().await;
    let mut kept = record(&alice);
    kept["requests"] = json!([{
        "rule": { "org": "acme", "unit": "app", "plugin": "deps", "rule": "critical" },
        "id": "r-9",
        "filedAt": "2026-11-24T11:59:00Z"
    }]);
    std::fs::write(record_path(&alice), kept.to_string()).unwrap();
    later(&alice, 300);
    (alice, dir)
}

#[tokio::test]
async fn a_request_that_stops_waiting_while_its_rule_is_broken_and_the_owner_did_not_decide_it_was_closed_by_the_team(
) {
    let (alice, _dir) = filed_and_gone().await;
    alice.read_plugins().await;
    let kept = record(&alice);
    assert_eq!(kept["requests"], json!([]), "no longer kept: {kept}");
    assert_eq!(
        kept["closedByTeam"].as_array().map(Vec::len),
        Some(1),
        "{kept}"
    );
    let line = agency_core::plugins::breakings::closed_by_team_line(&alice.node);
    assert!(line.is_some_and(|line| line.contains(": 1 ")));
}

/// The owner's answer `n`, through the node, to `target` in `org`'s team `team`.
fn decided(n: u8, org: &str, team: &str, target: &str) -> agency_core::decisions::DecisionRecord {
    agency_core::decisions::DecisionRecord {
        id: agency_proto::EnvelopeId::from_bytes([n; 16]),
        org: common::id(org),
        team: common::id(team),
        kind: agency_proto::EnvelopeKind::Answer,
        target: target.into(),
        title: None,
        choice_label: None,
        relayed_for: None,
        payload: agency_proto::Payload {
            text: "done".into(),
            choice: None,
            seen: None,
        },
        at: "2026-11-24T12:00:00Z".into(),
        is_local: false,
        by: None,
        signer: None,
        request: None,
    }
}

#[tokio::test]
async fn a_request_the_owner_decided_through_the_node_is_not_counted_as_closed_by_the_team() {
    let (alice, _dir) = filed_and_gone().await;
    alice
        .node
        .store()
        .append_decision(&decided(7, "acme", "app", "r-9"))
        .unwrap();
    alice.read_plugins().await;
    let kept = record(&alice);
    assert_eq!(kept["requests"], json!([]), "{kept}");
    assert_eq!(kept.get("closedByTeam"), None, "{kept}");
    assert_eq!(
        agency_core::plugins::breakings::closed_by_team_line(&alice.node),
        None
    );
}

/// A decision is the owner's on the node's request only in the request's own team: one on the same id in another team
/// of the org, or in another org, leaves it counted as closed by the team.
#[tokio::test]
async fn a_decision_on_the_same_id_in_another_team_or_org_does_not_stand_for_the_owners() {
    let (alice, _dir) = filed_and_gone().await;
    for (n, org, team) in [(7, "acme", "web"), (8, "beta", "app")] {
        alice
            .node
            .store()
            .append_decision(&decided(n, org, team, "r-9"))
            .unwrap();
    }
    alice.read_plugins().await;
    let kept = record(&alice);
    assert_eq!(
        kept["closedByTeam"].as_array().map(Vec::len),
        Some(1),
        "{kept}"
    );
}

/// A decision stands for the owner's only on its own request: one on another request of the team leaves this one
/// counted as closed by the team.
#[tokio::test]
async fn a_decision_on_another_request_of_the_team_does_not_stand_for_the_owners() {
    let (alice, _dir) = filed_and_gone().await;
    alice
        .node
        .store()
        .append_decision(&decided(7, "acme", "app", "r-8"))
        .unwrap();
    alice.read_plugins().await;
    let kept = record(&alice);
    assert_eq!(
        kept["closedByTeam"].as_array().map(Vec::len),
        Some(1),
        "{kept}"
    );
}

#[tokio::test]
async fn a_request_that_stops_waiting_once_its_rule_is_kept_again_is_not_counted_as_closed_by_the_team(
) {
    let (alice, dir) = filed_and_gone().await;
    answer_with(dir.path(), json!([{ "id": "critical", "value": "0" }]));
    alice.read_plugins().await;
    let kept = record(&alice);
    assert_eq!(kept.get("closedByTeam"), None, "{kept}");
}

#[tokio::test]
async fn a_teams_snapshot_names_the_requests_the_node_filed_in_it_and_no_other() {
    let (alice, _dir) = broken().await;
    let mut kept = record(&alice);
    let filed = |org: &str, unit: &str, id: &str| {
        json!({
            "rule": { "org": org, "unit": unit, "plugin": "deps", "rule": "critical" },
            "id": id,
            "filedAt": "2026-11-24T11:59:00Z"
        })
    };
    kept["requests"] = json!([
        filed("acme", "app", "r-9"),
        filed("acme", "product", "r-3"),
        filed("beta", "app", "r-4")
    ]);
    std::fs::write(record_path(&alice), kept.to_string()).unwrap();
    let (status, snapshot) =
        owner(&alice, Method::GET, "/api/orgs/acme/teams/app/view", None).await;
    assert_eq!(status, 200, "{snapshot}");
    assert_eq!(snapshot["ruleRequests"], json!(["r-9"]));
}
