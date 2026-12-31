//! A team's tickets on another node: the signed federation read that only a member of the org can make for
//! the path it signed, and the owner's route reading a team elsewhere live from its node (docs/protocol.md,
//! "Tickets" and "Federation routes").
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_adapters::peers::read_headers;
use agency_core::orgs;
use agency_core::peer_about::PeerAbout;
use agency_core::read_auth::sign_read;
use agency_core::tickets::{NODE_GIVES_NONE, NODE_SILENT, NODE_WRONG};
use agency_proto::about::{About, Capability};
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::tickets::{OrgTickets, Tickets};
use agency_proto::{Id, Role};
use common::{alice, get, id, joined_bob, memory_runtime, node, Running};
use reqwest::{Client, StatusCode};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const SAMPLE: &str = include_str!("../../../testdata/tickets.sample.json");
const PATH: &str = "/fed/v1/teams/acme/app/tickets";

fn sample() -> Tickets {
    serde_json::from_str(SAMPLE).unwrap()
}

fn reports(memory: &Arc<Mutex<MemoryRuntimeState>>) {
    memory.lock().unwrap().tickets = Some(Ok(sample()));
}

/// A federation read of alice's team's tickets by `reader`, signed for `signed_path`, sent to `sent`.
async fn federated(
    alice: &Running,
    reader: &Running,
    account: &Id,
    signed_path: &str,
    sent: &str,
) -> (StatusCode, String) {
    let auth = sign_read(
        reader.node.key(),
        account,
        "GET",
        signed_path,
        reader.node.now(),
    );
    let mut request = Client::new().get(format!("{}{sent}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    (response.status(), response.text().await.unwrap())
}

/// What the owner's route on `running` answers.
async fn org_tickets(running: &Running) -> (StatusCode, Value) {
    let response = get(running, "/api/orgs/acme/tickets").send().await.unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn reason_of(answer: &Value, team: &str) -> String {
    let unavailable = answer["unavailable"].as_array().unwrap();
    let found = unavailable.iter().find(|one| one["team"] == team);
    found.unwrap_or_else(|| panic!("{team} is unavailable: {answer}"))["reason"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The code of the reason team `team` has none, if the answer gives one.
fn code_of(answer: &Value, team: &str) -> Option<String> {
    let unavailable = answer["unavailable"].as_array().unwrap();
    let found = unavailable.iter().find(|one| one["team"] == team);
    found.unwrap_or_else(|| panic!("{team} is unavailable: {answer}"))["code"]
        .as_str()
        .map(str::to_owned)
}

#[tokio::test]
async fn a_team_on_another_node_is_read_live_from_its_node() {
    let (mut alice, memory) = alice().await;
    reports(&memory);
    let bob = joined_bob(&alice).await;

    let (status, answer) = org_tickets(&bob).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let tickets: OrgTickets = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(tickets.teams, vec![sample()], "alice's runtime's answer");
    assert!(tickets.unavailable.is_empty(), "{answer}");

    memory.lock().unwrap().tickets = None;
    let (status, answer) = org_tickets(&bob).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reason_of(&answer, "app"), NODE_GIVES_NONE);
    assert_eq!(code_of(&answer, "app").as_deref(), Some("notServed"));

    alice.stop().await;
    let (_, answer) = org_tickets(&bob).await;
    assert_eq!(reason_of(&answer, "app"), NODE_SILENT);
    assert_eq!(code_of(&answer, "app").as_deref(), Some("couldNotReach"));
    assert!(!answer.to_string().contains("127.0.0.1"), "no address");
}

#[tokio::test]
async fn a_federation_read_is_a_members_for_the_path_it_signed() {
    let (alice, memory) = alice().await;
    reports(&memory);
    let bob = joined_bob(&alice).await;
    let bob_id = id("bob");

    let (status, text) = federated(&alice, &bob, &bob_id, PATH, PATH).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(serde_json::from_str::<Tickets>(&text).unwrap(), sample());

    let refused = (StatusCode::NOT_FOUND, r#"{"error":"not found"}"#.to_owned());
    for (case, signed, sent) in [
        (
            "another team's path",
            "/fed/v1/teams/acme/other/tickets",
            PATH,
        ),
        (
            "the effort path",
            "/fed/v1/teams/acme/app/effort?days=14",
            PATH,
        ),
        (
            "a path with a query",
            "/fed/v1/teams/acme/app/tickets?x=1",
            PATH,
        ),
    ] {
        assert_eq!(
            federated(&alice, &bob, &bob_id, signed, sent).await,
            refused,
            "{case}"
        );
    }
    let stranger = node("mallory", memory_runtime().0).await;
    assert_eq!(
        federated(&alice, &stranger, &id("mallory"), PATH, PATH).await,
        refused,
        "a stranger"
    );
    let (status, _) = federated(
        &alice,
        &bob,
        &bob_id,
        "/fed/v1/teams/acme/nowhere/tickets",
        "/fed/v1/teams/acme/nowhere/tickets",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "a team that is not here");

    memory.lock().unwrap().tickets = None;
    let (status, _) = federated(&alice, &bob, &bob_id, PATH, PATH).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "a runtime that reports none");
}

#[tokio::test]
async fn an_answerer_does_not_read_a_teams_tickets() {
    let (alice, memory) = alice().await;
    reports(&memory);
    let carol = node("carol", memory_runtime().0).await;
    let link =
        agency_core::invites::invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    agency_core::invites::join(&carol.node, &link, |_| true)
        .await
        .unwrap();
    let (status, text) = federated(&alice, &carol, &id("carol"), PATH, PATH).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    for (field, said) in SAID {
        assert!(!text.contains(said), "{field}: {text}");
    }
    let bob = joined_bob(&alice).await;
    let (_, text) = federated(&alice, &bob, &id("bob"), PATH, PATH).await;
    for (field, said) in SAID {
        assert!(text.contains(said), "a member reads {field}: {text}");
    }
}

/// What the sample says in each field that tells how the tickets are gathered, and in `blocked`.
const SAID: [(&str, &str); 7] = [
    ("milestones", "Version 1.0"),
    ("iterations", "Iteration 12"),
    ("tracker", "github"),
    ("parent", r#""parent":"app#13""#),
    ("blocked", "waitingOnPrevious"),
    ("milestone", r#""milestone":"acme/app/2""#),
    ("iteration", r#""iteration":"acme/3/it-13""#),
];

/// A node that answers every request with `answer` (a status and a body) and counts the requests.
async fn stub_node(status: StatusCode, body: String) -> (String, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let counted = hits.clone();
    let app = axum::Router::new().fallback(move || {
        let (counted, body) = (counted.clone(), body.clone());
        async move {
            counted.fetch_add(1, Ordering::SeqCst);
            (status, [("content-type", "application/json")], body)
        }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, hits)
}

/// alice's node with a team `ext` on `url`, and `kept` as what alice has kept of that node.
async fn alice_with_ext(url: &str, kept: Option<(About, Duration)>) -> Running {
    let (alice, _) = alice().await;
    with_ext(alice, url, kept)
}

fn with_ext(alice: Running, url: &str, kept: Option<(About, Duration)>) -> Running {
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ext"), "ext", url),
    )
    .unwrap();
    if let Some((about, age)) = kept {
        let at = clock::format(alice.node.now() - age);
        let entry = PeerAbout {
            about: Some(about),
            read_at: Some(at.clone()),
            tried_at: at,
            ..PeerAbout::default()
        };
        let abouts = BTreeMap::from([(url.to_owned(), entry)]);
        alice
            .node
            .store()
            .save_peer_abouts(&id("acme"), &abouts)
            .unwrap();
    }
    alice
}

fn ext_sample(edit: impl FnOnce(&mut Value)) -> String {
    let mut tickets: Value = serde_json::from_str(SAMPLE).unwrap();
    tickets["team"] = "ext".into();
    edit(&mut tickets);
    tickets.to_string()
}

#[tokio::test]
async fn a_node_read_lately_without_the_capability_is_not_asked_and_its_release_is_named() {
    let (url, hits) = stub_node(StatusCode::OK, ext_sample(|_| ())).await;
    let mut about = About::of_release("0.2.0");
    about
        .capabilities
        .retain(|name| name != Capability::Tickets.name());
    let alice = alice_with_ext(&url, Some((about, Duration::hours(1)))).await;

    let (status, answer) = org_tickets(&alice).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let reason = reason_of(&answer, "ext");
    assert!(reason.contains("release 0.2.0"), "{reason}");
    assert!(reason.contains("needs an update"), "{reason}");
    assert_eq!(hits.load(Ordering::SeqCst), 0, "the route is not called");
}

#[tokio::test]
async fn a_node_that_was_not_read_is_asked_and_what_it_says_is_checked_and_made_printable() {
    let (url, hits) = stub_node(
        StatusCode::OK,
        ext_sample(|tickets| {
            tickets["withoutEpic"][0]["title"] = "Pay\u{202E}later".into();
            tickets["milestones"][0]["title"] = "One\u{202E}point".into();
            tickets["epics"][0]["children"][0]["parent"] = "secret#1".into();
        }),
    )
    .await;
    let alice = alice_with_ext(&url, None).await;
    let (_, answer) = org_tickets(&alice).await;
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let served = answer["teams"].as_array().unwrap();
    let ext = served.iter().find(|team| team["team"] == "ext").unwrap();
    assert_eq!(ext["withoutEpic"][0]["title"], "Pay?later");
    assert_eq!(ext["milestones"][0]["title"], "One?point");
    let child = &ext["epics"][0]["children"][0];
    assert_eq!(child["ref"], "app#12");
    assert!(
        child.get("parent").is_none(),
        "a parent not listed: {child}"
    );

    for (what, body) in [
        ("another team", sample_of_team("other")),
        ("another org", sample_of_org("elsewhere")),
        ("a ticket listed twice", twice()),
    ] {
        let (url, _) = stub_node(StatusCode::OK, body).await;
        let alice = alice_with_ext(&url, None).await;
        let (_, answer) = org_tickets(&alice).await;
        assert_eq!(reason_of(&answer, "ext"), NODE_WRONG, "{what}");
        assert_eq!(
            code_of(&answer, "ext").as_deref(),
            Some("badAnswer"),
            "{what}"
        );
    }
}

fn sample_of_team(team: &str) -> String {
    let mut tickets: Value = serde_json::from_str(SAMPLE).unwrap();
    tickets["team"] = team.into();
    tickets.to_string()
}

fn sample_of_org(org: &str) -> String {
    ext_sample(|tickets| tickets["org"] = org.into())
}

fn twice() -> String {
    ext_sample(|tickets| {
        let child = tickets["epics"][0]["children"][0].clone();
        tickets["withoutEpic"].as_array_mut().unwrap().push(child);
    })
}

#[tokio::test]
async fn a_reader_whose_reads_name_the_node_still_reads_the_tickets_there() {
    let (alice, memory) = alice().await;
    reports(&memory);
    let bob = joined_bob(&alice).await;
    // Bob's node reads alice's about, learns she lists readAudience, and names her node in its next read: from then on alice's
    // node takes no read of bob's account that does not name it.
    agency_core::views::refresh(&bob.node).await.unwrap();
    agency_core::views::refresh(&bob.node).await.unwrap();
    assert!(alice
        .node
        .store()
        .bound_readers()
        .unwrap()
        .contains(&id("bob")));

    let (status, answer) = org_tickets(&bob).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let tickets: OrgTickets = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(tickets.teams, vec![sample()], "read by name: {answer}");
}

fn about_without(release: &str, lacking: Capability) -> About {
    let mut about = About::of_release(release);
    about.capabilities.retain(|name| name != lacking.name());
    about
}

/// Every `prioritizeWith` that the answer for `team` carries.
fn targets_of(answer: &Value, team: &str) -> Vec<String> {
    let served = answer["teams"].as_array().unwrap();
    let ext = served.iter().find(|one| one["team"] == team).unwrap();
    let mut tickets: Vec<&Value> = ext["withoutEpic"].as_array().unwrap().iter().collect();
    for epic in ext["epics"].as_array().unwrap() {
        tickets.push(epic);
        tickets.extend(epic["children"].as_array().unwrap());
    }
    tickets
        .iter()
        .filter_map(|ticket| ticket["prioritizeWith"].as_str().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn a_team_whose_node_was_read_lately_without_prioritize_is_given_no_target_and_is_named() {
    let (url, hits) = stub_node(StatusCode::OK, ext_sample(|_| ())).await;
    let about = about_without("0.2.0", Capability::Prioritize);
    let alice = alice_with_ext(&url, Some((about, Duration::hours(1)))).await;

    let (status, answer) = org_tickets(&alice).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(hits.load(Ordering::SeqCst), 1, "its tickets are still read");
    assert!(targets_of(&answer, "ext").is_empty(), "{answer}");
    let named = answer["prioritizeUnavailable"].as_array().unwrap();
    assert_eq!(named.len(), 1, "{answer}");
    assert_eq!(named[0]["team"], "ext");
    let reason = named[0]["reason"].as_str().unwrap();
    assert!(reason.contains("release 0.2.0"), "{reason}");
    assert!(reason.contains("needs an update"), "{reason}");

    // What else the answer says of the team is untouched: the same tickets, with the targets left out.
    let mut expected: Value = serde_json::from_str(&ext_sample(|_| ())).unwrap();
    let served = answer["teams"].as_array().unwrap();
    let ext = served.iter().find(|one| one["team"] == "ext").unwrap();
    for ticket in expected["withoutEpic"].as_array_mut().unwrap() {
        ticket.as_object_mut().unwrap().remove("prioritizeWith");
    }
    for epic in expected["epics"].as_array_mut().unwrap() {
        epic.as_object_mut().unwrap().remove("prioritizeWith");
        for child in epic["children"].as_array_mut().unwrap() {
            child.as_object_mut().unwrap().remove("prioritizeWith");
        }
    }
    assert_eq!(ext, &expected);
}

#[tokio::test]
async fn a_team_whose_node_lists_prioritize_or_was_not_read_lately_keeps_its_targets() {
    for (case, kept) in [
        (
            "lists it",
            Some((About::of_release("0.5.0"), Duration::hours(1))),
        ),
        (
            "read too long ago",
            Some((
                about_without("0.2.0", Capability::Prioritize),
                Duration::days(4),
            )),
        ),
        ("never read", None),
    ] {
        let (url, _) = stub_node(StatusCode::OK, ext_sample(|_| ())).await;
        let alice = alice_with_ext(&url, kept).await;
        let (_, answer) = org_tickets(&alice).await;
        assert!(!targets_of(&answer, "ext").is_empty(), "{case}: {answer}");
        assert!(
            answer.get("prioritizeUnavailable").is_none(),
            "{case}: {answer}"
        );
    }
}

#[tokio::test]
async fn a_team_on_this_node_keeps_its_targets_whatever_is_kept_of_other_nodes() {
    let (alice, memory) = alice().await;
    reports(&memory);
    let (url, _) = stub_node(StatusCode::OK, ext_sample(|_| ())).await;
    let about = about_without("0.2.0", Capability::Prioritize);
    let alice = with_ext(alice, &url, Some((about, Duration::hours(1))));
    let (_, answer) = org_tickets(&alice).await;
    assert!(!targets_of(&answer, "app").is_empty(), "{answer}");
    assert!(targets_of(&answer, "ext").is_empty(), "{answer}");
    let named = answer["prioritizeUnavailable"].as_array().unwrap();
    assert_eq!(named.len(), 1, "only the team on the other node: {answer}");
}

/// An answer of `ext` that gives the places for a new ticket: one in no epic, one in each epic.
fn with_places(tickets: &mut Value) {
    tickets["createWith"] = "ext".into();
    for (index, epic) in tickets["epics"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        epic["createWith"] = format!("ext#e{index}").into();
    }
}

/// Every `createWith` the answer for `team` carries: the team's own, then each epic's.
fn places_of(answer: &Value, team: &str) -> Vec<String> {
    let served = answer["teams"].as_array().unwrap();
    let ext = served.iter().find(|one| one["team"] == team).unwrap();
    let mut places: Vec<String> = ext["createWith"]
        .as_str()
        .map(str::to_owned)
        .into_iter()
        .collect();
    for epic in ext["epics"].as_array().unwrap() {
        places.extend(epic["createWith"].as_str().map(str::to_owned));
    }
    places
}

#[tokio::test]
async fn a_team_whose_node_was_read_lately_without_createticket_is_given_no_place_and_is_named() {
    let (url, _) = stub_node(StatusCode::OK, ext_sample(with_places)).await;
    let about = about_without("0.2.0", Capability::CreateTicket);
    let alice = alice_with_ext(&url, Some((about, Duration::hours(1)))).await;

    let (status, answer) = org_tickets(&alice).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(places_of(&answer, "ext").is_empty(), "{answer}");
    let named = answer["createUnavailable"].as_array().unwrap();
    assert_eq!(named.len(), 1, "{answer}");
    assert_eq!(named[0]["team"], "ext");
    let reason = named[0]["reason"].as_str().unwrap();
    assert!(reason.contains("release 0.2.0"), "{reason}");
    assert!(reason.contains("needs an update"), "{reason}");
    assert!(
        answer.get("prioritizeUnavailable").is_none(),
        "the priority targets are a matter of their own capability: {answer}"
    );
    assert!(!targets_of(&answer, "ext").is_empty(), "{answer}");
}

#[tokio::test]
async fn a_team_whose_node_lists_createticket_or_was_not_read_lately_keeps_its_places() {
    for (case, kept) in [
        (
            "lists it",
            Some((About::of_release("0.5.0"), Duration::hours(1))),
        ),
        (
            "read too long ago",
            Some((
                about_without("0.2.0", Capability::CreateTicket),
                Duration::days(4),
            )),
        ),
        ("never read", None),
    ] {
        let (url, _) = stub_node(StatusCode::OK, ext_sample(with_places)).await;
        let alice = alice_with_ext(&url, kept).await;
        let (_, answer) = org_tickets(&alice).await;
        assert!(!places_of(&answer, "ext").is_empty(), "{case}: {answer}");
        assert!(
            answer.get("createUnavailable").is_none(),
            "{case}: {answer}"
        );
    }
}

#[tokio::test]
async fn a_team_with_a_malformed_place_for_a_new_ticket_is_unavailable() {
    let (url, _) = stub_node(
        StatusCode::OK,
        ext_sample(|tickets| tickets["createWith"] = "not a target!".into()),
    )
    .await;
    let alice = alice_with_ext(&url, None).await;
    let (_, answer) = org_tickets(&alice).await;
    assert!(places_of_opt(&answer, "ext").is_none(), "{answer}");
    let reason = reason_of(&answer, "ext");
    assert!(reason.contains("not what was asked for"), "{reason}");
}

fn places_of_opt(answer: &Value, team: &str) -> Option<Vec<String>> {
    let served = answer["teams"].as_array().unwrap();
    served
        .iter()
        .any(|one| one["team"] == team)
        .then(|| places_of(answer, team))
}

/// The answer of `ext` with a status and an assign target on each of its tickets in no epic.
fn with_change_targets(tickets: &mut serde_json::Value) {
    for ticket in tickets["withoutEpic"].as_array_mut().unwrap() {
        ticket["statusWith"] = ticket["ref"].clone();
        ticket["assignWith"] = ticket["ref"].clone();
    }
}

#[tokio::test]
async fn a_team_whose_node_cannot_change_a_task_is_given_no_target_for_it_and_is_named() {
    for (capability, target, other, named) in [
        (
            Capability::SetStatus,
            "statusWith",
            "assignWith",
            "statusUnavailable",
        ),
        (
            Capability::Assign,
            "assignWith",
            "statusWith",
            "assignUnavailable",
        ),
    ] {
        let (url, _) = stub_node(StatusCode::OK, ext_sample(with_change_targets)).await;
        let about = about_without("0.2.0", capability);
        let alice = alice_with_ext(&url, Some((about, Duration::hours(1)))).await;

        let (status, answer) = org_tickets(&alice).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        let teams = answer["teams"].to_string();
        assert!(!teams.contains(&format!("\"{target}\"")), "{answer}");
        assert!(teams.contains(&format!("\"{other}\"")), "{answer}");
        assert_eq!(answer[named].as_array().unwrap().len(), 1, "{answer}");
        assert_eq!(answer[named][0]["team"], "ext", "{answer}");
    }
}
