//! A KPI's numbers from a plugin ("A KPI's numbers from a plugin" in docs/protocol.md), with a real command: the owner
//! links a KPI to an output of an attached plugin; the node enters the numbers of the days that are over, once, and
//! never over a number that is there; and nobody but the owner reaches the links.
mod common;

use agency_proto::clock::{self, Duration};
use agency_proto::observation::Uncounted;
use agency_proto::org::OrgDefinition;
use common::agent_keys::{grant_in, key, send_with, sign};
use common::agent_unit::{agent_key, delegated};
use common::guests::{call, CAROL};
use common::plugin_reads::*;
use common::plugins::owner;
use common::{id, Running, TOKEN};
use reqwest::Method;
use serde_json::{json, Value};
use tempfile::TempDir;

const SOURCE: &str = "/api/orgs/acme/kpis/open-work/source";
const SOURCES: &str = "/api/orgs/acme/kpi-sources";
const OUTCOMES: &str = "/api/orgs/acme/outcomes";

fn link() -> Value {
    json!({ "unit": "app", "plugin": "deps", "output": "open" })
}

/// The day `back` days before the node's today.
fn day(alice: &Running, back: i64) -> String {
    clock::format(alice.node.now() - Duration::days(back))[..10].to_owned()
}

/// The next version of acme, with a KPI that counts and one in money, signed by the root.
fn with_kpis(alice: &Running) {
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = serde_json::to_value(&current.body).unwrap();
    body["kpis"] = json!([
        { "id": "open-work", "label": "Open work", "kind": "product", "unit": "count", "goodWhen": "lower" },
        { "id": "revenue", "label": "Revenue", "kind": "business", "unit": "money", "currency": "JPY", "goodWhen": "higher" },
    ]);
    body["version"] = json!(current.body.version + 1);
    body["prev"] = json!(current.digest());
    let next: OrgDefinition = serde_json::from_value(body).unwrap();
    let signed =
        agency_proto::Signed::sign(agency_proto::Kind::Org, next, id("alice"), alice.node.key())
            .unwrap();
    alice.node.store().save_org(&signed).unwrap();
}

/// The plugin answers `numbers` of its output `open` from its next read on.
fn answers(dir: &TempDir, numbers: &[(String, &str)]) {
    let mut given = answer();
    given["numbers"] = numbers
        .iter()
        .map(|(date, value)| json!({ "output": "open", "date": date, "value": value }))
        .collect();
    std::fs::write(dir.path().join("answer.json"), given.to_string()).unwrap();
}

/// Alice's node with the two KPIs, and the plugin `deps`, which declares the output `open` (a count), attached to `app`.
async fn with_output() -> (Running, TempDir) {
    let (alice, dir) = with_plugin(deps).await;
    with_kpis(&alice);
    let mut described = described(true);
    described["outputs"] = json!([{ "id": "open", "label": "Open", "unit": "count" }]);
    std::fs::write(dir.path().join("describe.json"), described.to_string()).unwrap();
    alice.describe_plugins().await.unwrap();
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    (alice, dir)
}

/// Each number of the KPI `open-work`: its day, value and source.
async fn entered(alice: &Running) -> Vec<(String, f64, String)> {
    let (status, outcomes) = owner(alice, Method::GET, OUTCOMES, None).await;
    assert_eq!(status, 200, "{outcomes}");
    let series = outcomes["series"].as_array().unwrap();
    let open = series
        .iter()
        .find(|one| one["kpi"]["id"] == "open-work")
        .unwrap();
    open["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            let source = one["source"]["name"].as_str().unwrap_or("by hand");
            (
                one["date"].as_str().unwrap().to_owned(),
                one["value"].as_f64().unwrap(),
                source.to_owned(),
            )
        })
        .collect()
}

#[tokio::test]
async fn a_linked_kpi_takes_the_finished_days_and_not_today() {
    let (alice, dir) = with_output().await;
    let (yesterday, today) = (day(&alice, 1), day(&alice, 0));
    answers(&dir, &[(yesterday.clone(), "3"), (today, "4")]);
    let (status, made) = owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    assert_eq!(status, 200, "{made}");
    let (_, list) = owner(&alice, Method::GET, SOURCES, None).await;
    let mut wanted = link();
    wanted["kpi"] = json!("open-work");
    assert_eq!(list, json!({ "sources": [wanted] }));
    assert_eq!(alice.read_plugins().await, 1);
    assert_eq!(entered(&alice).await, [(yesterday, 3.0, "deps".to_owned())]);
}

#[tokio::test]
async fn the_last_number_a_read_gave_for_a_day_is_entered_once_the_day_is_over() {
    let (alice, dir) = with_output().await;
    let first = day(&alice, 0);
    answers(&dir, &[(first.clone(), "3")]);
    owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    alice.read_plugins().await;
    assert_eq!(entered(&alice).await, [], "the day is not over");
    later(&alice, 86_400);
    answers(&dir, &[(day(&alice, 0), "9")]);
    assert_eq!(alice.read_plugins().await, 1);
    // Back to the first day, where the owner's sign-in is still good: what was entered stays.
    later(&alice, -86_400);
    assert_eq!(entered(&alice).await, [(first, 3.0, "deps".to_owned())]);
}

#[tokio::test]
async fn a_number_that_is_there_is_never_written_over_and_a_link_made_after_a_read_enters_at_once()
{
    let (alice, dir) = with_output().await;
    let (before, yesterday) = (day(&alice, 2), day(&alice, 1));
    let by_hand = json!({ "kpi": "open-work", "date": yesterday, "value": 7.0 });
    let (status, made) = owner(
        &alice,
        Method::POST,
        "/api/orgs/acme/outcomes/observations",
        Some(by_hand),
    )
    .await;
    assert_eq!(status, 200, "{made}");
    answers(&dir, &[(before.clone(), "2"), (yesterday.clone(), "3")]);
    alice.read_plugins().await;
    let (status, made) = owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(
        entered(&alice).await,
        [
            (before, 2.0, "deps".to_owned()),
            (yesterday, 7.0, "by hand".to_owned())
        ]
    );
}

#[tokio::test]
async fn a_link_is_refused_what_cannot_give_the_kpi_its_numbers() {
    let (alice, _dir) = with_output().await;
    for (kpi, body, wanted) in [
        ("revenue", link(), 400),
        (
            "open-work",
            json!({ "unit": "app", "plugin": "deps", "output": "nothing" }),
            400,
        ),
        (
            "open-work",
            json!({ "unit": "product", "plugin": "deps", "output": "open" }),
            404,
        ),
        ("nothing", link(), 404),
        (
            "open-work",
            json!({ "unit": "app", "plugin": "deps", "output": "open", "org": "acme" }),
            400,
        ),
    ] {
        let path = format!("/api/orgs/acme/kpis/{kpi}/source");
        let (status, answer) = owner(&alice, Method::PUT, &path, Some(body.clone())).await;
        assert_eq!(status, wanted, "{kpi} {body}: {answer}");
    }
    let (_, list) = owner(&alice, Method::GET, SOURCES, None).await;
    assert_eq!(list, json!({ "sources": [] }));
}

#[tokio::test]
async fn an_unlinked_kpi_and_a_detached_plugin_enter_nothing_more() {
    let (alice, dir) = with_output().await;
    answers(&dir, &[(day(&alice, 1), "3")]);
    owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    assert_eq!(owner(&alice, Method::DELETE, SOURCE, None).await.0, 204);
    alice.read_plugins().await;
    assert_eq!(entered(&alice).await, []);

    owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    assert_eq!(owner(&alice, Method::DELETE, ATTACHED, None).await.0, 204);
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    let (_, list) = owner(&alice, Method::GET, SOURCES, None).await;
    assert_eq!(
        list,
        json!({ "sources": [] }),
        "the link went with the attachment"
    );
}

#[tokio::test]
async fn nobody_but_the_owner_reaches_the_links_an_agents_key_and_its_machine_included() {
    let (alice, _dir) = with_output().await;
    for (method, path) in [
        (Method::GET, SOURCES),
        (Method::PUT, SOURCE),
        (Method::DELETE, SOURCE),
    ] {
        let body = (method == Method::PUT).then(link);
        let (status, answer) = call(&alice, method.clone(), path, CAROL, body).await;
        assert_eq!(status, 403, "a guest {method} {path}: {answer}");
    }

    // An agent's key, as its calls arrive through the tunnel, and the same key's call from the node's own machine.
    grant_in(&alice, "app", 1, "backend");
    let body = link().to_string().into_bytes();
    for more in [vec![("cf-connecting-ip", "203.0.113.7")], vec![]] {
        let signed = sign(&alice, &key(1), "PUT", SOURCE, &body);
        let (status, answer) = send_with(&alice, "PUT", SOURCE, &body, &signed, &more).await;
        let is_refused = matches!(status.as_u16(), 401 | 403);
        assert!(is_refused, "{more:?}: {status} {answer}");
    }

    // An agent on the owner's machine holds the write token; on a node with a sign-in that is not enough.
    let answer = reqwest::Client::new()
        .put(format!("{}{SOURCE}", alice.url()))
        .header("x-agency-token", TOKEN)
        .json(&link())
        .send()
        .await
        .unwrap();
    assert!(!answer.status().is_success(), "{}", answer.status());

    let (_, list) = owner(&alice, Method::GET, SOURCES, None).await;
    assert_eq!(
        list,
        json!({ "sources": [] }),
        "no refused call linked anything"
    );
}

#[tokio::test]
async fn an_agents_delegated_unit_key_reaches_no_link() {
    let alice = delegated(5).await;
    let body = link().to_string().into_bytes();
    for more in [vec![("cf-connecting-ip", "203.0.113.7")], vec![]] {
        let signed = sign(&alice, &agent_key(), "PUT", SOURCE, &body);
        let (status, answer) = send_with(&alice, "PUT", SOURCE, &body, &signed, &more).await;
        // Refused for who calls: a call that reached the route would be told 404 or 400 about what it names.
        let is_refused = matches!(status.as_u16(), 401 | 403);
        assert!(is_refused, "{more:?}: {status} {answer}");
    }
}

/// Both files decide which KPI says that its plugin cannot give a number: without either, the answer would say less
/// than is true, so there is none.
#[tokio::test]
async fn the_outcomes_are_not_read_without_the_attachments_or_the_links() {
    for file in ["plugins/state.json", "kpi-sources.json"] {
        let (alice, _dir) = with_output().await;
        owner(&alice, Method::PUT, SOURCE, Some(link())).await;
        let (status, answer) = owner(&alice, Method::GET, OUTCOMES, None).await;
        assert_eq!(status, 200, "{file}: {answer}");
        std::fs::write(alice.data_dir().join(file), "{ not json").unwrap();
        let (status, answer) = owner(&alice, Method::GET, OUTCOMES, None).await;
        assert_eq!(status, 500, "{file}: {answer}");
    }
}

/// The KPIs whose series say that their plugin cannot give a number. Asked of the node itself, since the owner's
/// sign-in does not last as long as these tests move the clock.
fn unread(alice: &Running) -> Vec<String> {
    let outcomes = agency_core::outcomes::outcomes(&alice.node, &id("acme"), None).unwrap();
    let marked = outcomes.series.into_iter().filter(|one| one.unread);
    marked.map(|one| one.kpi.id.as_str().to_owned()).collect()
}

/// Reads the plugin again, a day on, when it answers that it could not give `outputs`.
async fn read_without(alice: &Running, dir: &TempDir, outputs: &[&str]) {
    let mut given = answer();
    given["unread"] = json!(outputs);
    std::fs::write(dir.path().join("answer.json"), given.to_string()).unwrap();
    later(alice, 86_400);
    assert_eq!(alice.read_plugins().await, 1);
}

#[tokio::test]
async fn a_linked_kpi_says_when_its_plugin_cannot_give_the_number() {
    let (alice, dir) = with_output().await;
    owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    assert!(unread(&alice).is_empty(), "nothing has been read yet");
    read_without(&alice, &dir, &[]).await;
    assert!(unread(&alice).is_empty());
    read_without(&alice, &dir, &["other"]).await;
    assert!(unread(&alice).is_empty(), "another output's");
    read_without(&alice, &dir, &["open"]).await;
    assert_eq!(unread(&alice), ["open-work"]);
    read_without(&alice, &dir, &[]).await;
    assert!(unread(&alice).is_empty());
}

#[tokio::test]
async fn a_linked_kpi_says_so_while_the_plugins_panel_is_not_current_and_not_while_it_is_off() {
    let (alice, dir) = with_output().await;
    owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    set_mode(dir.path(), "fail");
    alice.read_plugins().await;
    assert_eq!(unread(&alice), ["open-work"], "never read");
    set_mode(dir.path(), "ok");
    read_without(&alice, &dir, &[]).await;
    assert!(unread(&alice).is_empty());
    set_mode(dir.path(), "fail");
    later(&alice, 86_400);
    alice.read_plugins().await;
    assert_eq!(unread(&alice), ["open-work"], "the last answer is stale");
    // Back to where the owner's sign-in is still good.
    later(&alice, -172_800);
    let (status, made) = owner(&alice, Method::POST, "/api/plugins/deps/off", None).await;
    assert_eq!(status, 200, "{made}");
    assert!(unread(&alice).is_empty(), "off: no panel says anything");
}

/// Why each KPI that says its plugin has no number to take has none.
fn uncounted(alice: &Running) -> Vec<(String, Uncounted)> {
    let outcomes = agency_core::outcomes::outcomes(&alice.node, &id("acme"), None).unwrap();
    let why = outcomes.series.into_iter().filter_map(|one| {
        let kpi = one.kpi.id.as_str().to_owned();
        one.uncounted.map(|why| (kpi, why))
    });
    why.collect()
}

/// Reads the plugin again, a day on, when it lists its outputs under each name of `lists`.
async fn read_listing(alice: &Running, dir: &TempDir, lists: &[(&str, &str)]) {
    let mut given = answer();
    for (name, output) in lists {
        given[*name] = json!([output]);
    }
    std::fs::write(dir.path().join("answer.json"), given.to_string()).unwrap();
    later(alice, 86_400);
    assert_eq!(alice.read_plugins().await, 1);
}

#[tokio::test]
async fn a_linked_kpi_says_why_its_plugin_has_no_number_to_take() {
    let (alice, dir) = with_output().await;
    owner(&alice, Method::PUT, SOURCE, Some(link())).await;
    for (name, why) in [
        ("nothingToCount", Uncounted::NothingToCount),
        ("countedElsewhere", Uncounted::CountedElsewhere),
        ("noTeamOrRepository", Uncounted::NoTeamOrRepository),
        ("sharedRepository", Uncounted::SharedRepository),
    ] {
        read_listing(&alice, &dir, &[(name, "open")]).await;
        assert_eq!(uncounted(&alice), [("open-work".to_owned(), why)], "{name}");
        assert!(unread(&alice).is_empty(), "{name}: nothing failed");
        read_listing(&alice, &dir, &[(name, "other")]).await;
        assert!(uncounted(&alice).is_empty(), "{name}: another output's");
    }
    // A read that failed for the output comes first: the two are never said together.
    let both = [("unread", "open"), ("nothingToCount", "open")];
    read_listing(&alice, &dir, &both).await;
    assert_eq!(unread(&alice), ["open-work"]);
    assert!(uncounted(&alice).is_empty());
    // A panel that is no longer current says that it cannot be read, not what it said before.
    read_listing(&alice, &dir, &[("nothingToCount", "open")]).await;
    later(&alice, 86_400);
    assert!(uncounted(&alice).is_empty());
    assert_eq!(unread(&alice), ["open-work"]);
}
