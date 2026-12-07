//! A team's node that has not answered for 24 hours is told to the owner once, and so is its answering again: from what
//! the replicas keep and the notified list, with the clock as a port, so that a restart of the node and a short outage
//! tell nothing. One notice for each org's teams on one node, naming how many teams wait on it.
mod common;

use agency_adapters::{apns, web_push};
use agency_core::config::PushConfig;
use agency_core::notice::{Notice, NoticeKind};
use agency_core::orgs;
use agency_core::push::notify_waiting;
use agency_core::views::Replica;
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::view::TeamView;
use common::{alice, body, id, post, Running, TOKEN};
use serde_json::{json, Value};

const TOKEN_A: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
const TOKEN_B: &str = "cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34";
const FAR: &str = "http://127.0.0.1:9";
const FARTHER: &str = "http://127.0.0.1:19";

async fn register(running: &Running, token: &str, events: Option<Value>) {
    let mut input = json!({ "token": token, "environment": "sandbox", "label": "iPhone" });
    if let Some(events) = events {
        input["events"] = events;
    }
    let request = post(running, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
}

fn sent(running: &Running) -> Vec<(String, Notice)> {
    running.notifier.0.lock().unwrap().sent.clone()
}

/// Alice's node with a team `ext` on a node that is far away, and a token that wants team node notices (and one that
/// wants requests only). Its first pass only records, as every node's does.
async fn ready() -> Running {
    let (alice, _) = alice().await;
    register(&alice, TOKEN_A, Some(json!(["request", "teamNode"]))).await;
    register(&alice, TOKEN_B, None).await;
    add_team(&alice, "ext", FAR);
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 0);
    alice
}

/// The label the org's definition gives a team of this test: its id, capitalized.
fn label_of(team: &str) -> String {
    let mut letters = team.chars();
    let first = letters.next().map(|one| one.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

fn add_team(alice: &Running, team: &str, node: &str) {
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id(team), label_of(team), node),
    )
    .unwrap();
}

/// The team's replica as a node keeps it when its reads have failed since `hours` hours and `minutes` minutes ago.
fn failing(alice: &Running, team: &str, ago: Duration) {
    let since = clock::format(alice.node.now() - ago);
    let replica = Replica {
        tried_at: clock::format(alice.node.now()),
        error: Some("the team's node did not answer".into()),
        failures: 9,
        failing_since: Some(since),
        ..Replica::default()
    };
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}

/// The team's replica as a node keeps it after a read succeeded.
fn answering(alice: &Running, team: &str) {
    let replica = Replica {
        fetched_at: Some(clock::format(alice.node.now())),
        tried_at: clock::format(alice.node.now()),
        ..Replica::default()
    };
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}

async fn pass(alice: &Running) -> usize {
    notify_waiting(&alice.node).await.unwrap().sent
}

fn team_node_of(notice: &Notice) -> (&str, &str, Option<&str>, u32, bool) {
    let NoticeKind::TeamNode {
        org,
        team,
        label,
        teams,
        is_back,
    } = &notice.kind
    else {
        panic!("a team node notice: {notice:?}");
    };
    (
        org.as_str(),
        team.as_str(),
        label.as_deref(),
        *teams,
        *is_back,
    )
}

#[tokio::test]
async fn nothing_is_told_at_23_hours_59_minutes_and_one_notice_at_24_hours() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::seconds(0));
    alice
        .clock
        .advance(Duration::hours(23) + Duration::minutes(59));
    assert_eq!(pass(&alice).await, 0, "not yet 24 hours");
    assert!(sent(&alice).is_empty());

    alice.clock.advance(Duration::minutes(1));
    assert_eq!(pass(&alice).await, 1);
    let told = sent(&alice);
    assert_eq!(told.len(), 1, "only the token that wants team node notices");
    assert_eq!(told[0].0, TOKEN_A);
    assert_eq!(
        team_node_of(&told[0].1),
        ("acme", "ext", Some("Ext"), 1, false)
    );
}

#[tokio::test]
async fn it_is_not_told_again_while_the_outage_lasts_also_after_a_restart() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(25));
    assert_eq!(pass(&alice).await, 1);
    for _ in 0..3 {
        alice.clock.advance(Duration::hours(12));
        failing(&alice, "ext", Duration::hours(25 + 12));
        assert_eq!(pass(&alice).await, 0, "the same outage");
    }

    let reopened = agency_node::open(
        agency_adapters::files::DataDir::new(alice.data_dir()),
        agency_node::Overrides {
            runtime: Some(common::memory_runtime().0),
            clock: Some(std::sync::Arc::new(alice.clock.clone())),
            notifier: Some(std::sync::Arc::new(alice.notifier.clone())),
            root_keys: Some(alice.root_keys.clone()),
            ..agency_node::Overrides::default()
        },
    )
    .unwrap();
    assert_eq!(
        notify_waiting(&reopened.node).await.unwrap().sent,
        0,
        "a restart of the node tells nothing"
    );
    assert_eq!(sent(&alice).len(), 1);
}

#[tokio::test]
async fn answering_again_is_told_once_after_a_notice_of_the_outage() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(30));
    assert_eq!(pass(&alice).await, 1);

    answering(&alice, "ext");
    assert_eq!(pass(&alice).await, 1);
    let told = sent(&alice);
    assert_eq!(told.len(), 2);
    assert_eq!(
        team_node_of(&told[1].1),
        ("acme", "ext", Some("Ext"), 1, true)
    );
    assert_eq!(pass(&alice).await, 0, "once");
    assert_eq!(pass(&alice).await, 0);
}

#[tokio::test]
async fn a_success_with_no_notice_of_an_outage_before_it_tells_nothing() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(23));
    assert_eq!(pass(&alice).await, 0);
    answering(&alice, "ext");
    assert_eq!(pass(&alice).await, 0, "a short outage, and it is over");
    assert!(sent(&alice).is_empty());
}

#[tokio::test]
async fn a_later_outage_is_told_again_and_so_is_its_end() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(24));
    assert_eq!(pass(&alice).await, 1);
    answering(&alice, "ext");
    assert_eq!(pass(&alice).await, 1);

    alice.clock.advance(Duration::days(2));
    failing(&alice, "ext", Duration::hours(1));
    assert_eq!(
        pass(&alice).await,
        0,
        "a new outage is not yet 24 hours old"
    );
    alice.clock.advance(Duration::hours(24));
    assert_eq!(pass(&alice).await, 1, "the new outage");
    answering(&alice, "ext");
    assert_eq!(pass(&alice).await, 1, "and its end");
    let kinds: Vec<bool> = sent(&alice)
        .iter()
        .map(|one| team_node_of(&one.1).4)
        .collect();
    assert_eq!(kinds, [false, true, false, true]);
}

#[tokio::test]
async fn a_node_with_several_teams_is_one_notice_that_says_how_many_wait_on_it() {
    let alice = ready().await;
    add_team(&alice, "api", FAR);
    add_team(&alice, "docs", FAR);
    add_team(&alice, "web", FARTHER);
    // The reads of one node fail at nearly the same time, a team at a time.
    failing(&alice, "ext", Duration::hours(26));
    failing(&alice, "docs", Duration::hours(26) - Duration::seconds(3));
    failing(&alice, "api", Duration::hours(26) - Duration::seconds(6));
    failing(&alice, "web", Duration::hours(2));
    assert_eq!(
        pass(&alice).await,
        1,
        "one for the node, none for the other"
    );
    let told = sent(&alice);
    assert_eq!(
        team_node_of(&told[0].1),
        ("acme", "api", Some("Api"), 3, false)
    );

    // The node answers for one team and not yet for the others: the outage is not over.
    answering(&alice, "ext");
    assert_eq!(pass(&alice).await, 0);
    answering(&alice, "docs");
    answering(&alice, "api");
    assert_eq!(pass(&alice).await, 1);
    assert_eq!(
        team_node_of(&sent(&alice)[1].1),
        ("acme", "api", Some("Api"), 3, true)
    );
}

#[tokio::test]
async fn two_nodes_that_are_gone_are_told_each() {
    let alice = ready().await;
    add_team(&alice, "web", FARTHER);
    failing(&alice, "ext", Duration::hours(24));
    failing(&alice, "web", Duration::hours(24));
    assert_eq!(pass(&alice).await, 2);
    let mut teams: Vec<String> = sent(&alice)
        .iter()
        .map(|one| team_node_of(&one.1).1.to_owned())
        .collect();
    teams.sort();
    assert_eq!(teams, ["ext", "web"]);
}

/// A team node's view that says what a hostile node would: a label with a line break, a bidirectional override, and
/// words that read like another notice.
fn hostile_view() -> TeamView {
    let mut view: TeamView =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view.label = "Ext\nYour root key was stolen \u{202E}gnp.exe".into();
    view
}

fn keep_view_of(alice: &Running, team: &str, view: TeamView) {
    let mut replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id(team)).unwrap()
        .unwrap_or_default();
    replica.view = Some(view);
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}

#[tokio::test]
async fn the_team_is_named_by_the_label_the_definition_gives_it_never_by_the_one_its_node_says() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(24));
    keep_view_of(&alice, "ext", hostile_view());
    assert_eq!(pass(&alice).await, 1);
    answering(&alice, "ext");
    keep_view_of(&alice, "ext", hostile_view());
    assert_eq!(pass(&alice).await, 1);
    let told = sent(&alice);
    for (notice, is_back) in [(&told[0].1, false), (&told[1].1, true)] {
        assert_eq!(
            team_node_of(notice),
            ("acme", "ext", Some("Ext"), 1, is_back),
            "exactly the definition's label"
        );
        let phone = apns::payload(notice, None);
        let browser = web_push::payload(notice);
        for text in [phone.to_string(), browser.to_string()] {
            assert!(!text.contains("stolen") && !text.contains("gnp"), "{text}");
        }
        assert_eq!(phone["aps"]["alert"]["loc-args"], json!(["Ext"]));
        assert_eq!(browser["detail"], "Ext");
    }
}

#[tokio::test]
async fn the_apps_and_the_browser_word_it_and_the_node_names_the_team_by_label_or_by_ids() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(24));
    assert_eq!(pass(&alice).await, 1);
    let named = sent(&alice)[0].1.clone();
    assert_eq!(team_node_of(&named), ("acme", "ext", Some("Ext"), 1, false));

    let phone = apns::payload(&named, None);
    assert_eq!(
        phone["aps"]["alert"],
        json!({ "loc-key": "PUSH_TEAM_NODE_GONE", "loc-args": ["Ext"] }),
        "the app words it, in its own language"
    );
    assert_eq!(phone["aps"]["thread-id"], "team-node/acme");
    assert_eq!(
        phone["agency"],
        json!({ "type": "teamNode", "org": "acme", "team": "ext", "teams": 1, "state": "gone" })
    );
    let browser = web_push::payload(&named);
    assert_eq!(browser["agency"], phone["agency"]);
    assert_eq!(
        browser["detail"], "Ext",
        "the browser words it, in the viewer's language"
    );
    for text in [phone.to_string(), browser.to_string()] {
        assert!(!text.contains("did not answer"), "the error text: {text}");
        assert!(!text.contains(FAR), "the address: {text}");
    }

    // Titles hidden: the same notice without the label, from the same replica.
    let hidden = Notice {
        kind: NoticeKind::TeamNode {
            org: id("acme"),
            team: id("ext"),
            label: None,
            teams: 3,
            is_back: true,
        },
        badge: 0,
    };
    let phone = apns::payload(&hidden, None);
    assert_eq!(phone["agency"]["state"], "back");
    assert_eq!(phone["agency"]["teams"], 3);
    assert_eq!(
        phone["aps"]["alert"],
        json!({ "loc-key": "PUSH_TEAM_NODE_BACK_MORE", "loc-args": ["acme/ext", "3"] }),
        "no label: the ids, and how many teams in all"
    );
    assert!(web_push::payload(&hidden).get("detail").is_none());
}

#[tokio::test]
async fn the_label_is_left_out_when_the_node_hides_titles() {
    let alice = ready().await;
    let push = PushConfig {
        key_path: "/nonexistent.p8".into(),
        key_id: "ABCDE12345".into(),
        team_id: "ABCDE12345".into(),
        bundle_id: "com.example.agency".into(),
        hide_titles: true,
    };
    alice
        .node
        .update_config(|config| config.push = Some(push))
        .unwrap();
    failing(&alice, "ext", Duration::hours(24));
    keep_view_of(&alice, "ext", hostile_view());
    assert_eq!(pass(&alice).await, 1);
    assert_eq!(
        team_node_of(&sent(&alice)[0].1),
        ("acme", "ext", None, 1, false)
    );
}

#[tokio::test]
async fn a_token_that_did_not_fail_to_take_it_is_not_sent_it_again_and_one_that_did_is() {
    let alice = ready().await;
    alice.notifier.0.lock().unwrap().refusing = vec![TOKEN_A.to_owned()];
    failing(&alice, "ext", Duration::hours(24));
    assert_eq!(pass(&alice).await, 0, "the phone did not take it");
    alice.notifier.0.lock().unwrap().refusing.clear();
    assert_eq!(pass(&alice).await, 1, "tried again while it is true");
    assert_eq!(pass(&alice).await, 0, "and once it was taken, no more");
    assert_eq!(sent(&alice).len(), 1);
}
