//! `teamNodeNotices` of `/api/me`: what the push kind `teamNode` tells of now, for the owner's app that reads the node
//! instead of being pushed to. The same bound of 24 hours and the same names as the push, to the owner alone.
mod common;

use agency_core::orgs;
use agency_core::peer_about::PeerAbout;
use agency_core::push::notify_waiting;
use agency_core::push_team_nodes::team_node_notices;
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use common::guests::{call, with_guest, CAROL};
use common::team_nodes::{add_team, answering, failing, hostile_view, keep_view_of, FAR, FARTHER};
use common::{alice, body, get, id, memory_runtime, node, Running};
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::BTreeMap;

async fn me(running: &Running) -> Value {
    let (status, answer) = body(get(running, "/api/me").send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

async fn notices(running: &Running) -> Value {
    me(running).await["teamNodeNotices"].clone()
}

/// Alice's node with a team `ext` on a node that is far away, after the first pass, which only records.
async fn ready() -> Running {
    let (alice, _) = alice().await;
    add_team(&alice, "ext", FAR);
    notify_waiting(&alice.node).await.unwrap();
    alice
}

#[tokio::test]
async fn a_node_is_in_the_list_from_24_hours_of_silence_and_not_a_minute_before() {
    let alice = ready().await;
    assert_eq!(
        notices(&alice).await,
        json!([]),
        "there though empty, for a client to know"
    );
    let since = clock::format(alice.node.now());
    failing(&alice, "ext", Duration::seconds(0));
    alice
        .clock
        .advance(Duration::hours(23) + Duration::minutes(59));
    assert_eq!(notices(&alice).await, json!([]), "not yet 24 hours");

    alice.clock.advance(Duration::minutes(1));
    let listed = notices(&alice).await;
    let node = listed[0]["node"].as_str().unwrap().to_owned();
    assert_eq!(node.len(), 16);
    assert_eq!(
        listed,
        json!([{
            "org": "acme", "node": node, "since": since, "state": "gone",
            "team": "ext", "label": "Ext", "teams": 1
        }])
    );
}

#[tokio::test]
async fn one_silence_keeps_its_name_until_it_ends_and_after() {
    let alice = ready().await;
    add_team(&alice, "api", FAR);
    failing(&alice, "ext", Duration::hours(26));
    failing(&alice, "api", Duration::hours(25));
    let gone = notices(&alice).await[0].clone();
    assert_eq!((&gone["team"], &gone["teams"]), (&json!("api"), &json!(2)));
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(
        notices(&alice).await,
        json!([gone]),
        "told or not, it is the same"
    );

    // The node answers for one team only: the silence goes on, under the same name.
    answering(&alice, "ext");
    let on = notices(&alice).await[0].clone();
    assert_eq!(on["state"], "gone");
    answering(&alice, "api");
    let back = notices(&alice).await[0].clone();
    assert_eq!(back["state"], "back");
    assert_eq!(back["teams"], 2);
    for one in [&on, &back] {
        assert_eq!(
            (&one["node"], &one["since"]),
            (&gone["node"], &gone["since"])
        );
    }

    // The end stays in the list also once it was pushed, and while a single read fails: a client reads now and then.
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(notices(&alice).await, json!([back]));
    failing(&alice, "ext", Duration::hours(1));
    assert_eq!(notices(&alice).await, json!([back]));

    alice.clock.advance(Duration::hours(23));
    let again = notices(&alice).await;
    assert_eq!(again.as_array().unwrap().len(), 1);
    assert_eq!(again[0]["state"], "gone");
    assert_ne!(again[0]["since"], gone["since"], "another silence");
}

#[tokio::test]
async fn an_answer_with_no_silence_of_24_hours_before_it_is_not_in_the_list() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(23));
    notify_waiting(&alice.node).await.unwrap();
    answering(&alice, "ext");
    assert_eq!(notices(&alice).await, json!([]));
}

#[tokio::test]
async fn a_node_the_org_no_longer_names_did_not_answer_and_is_not_in_the_list() {
    let alice = ready().await;
    failing(&alice, "ext", Duration::hours(24));
    notify_waiting(&alice.node).await.unwrap();
    orgs::move_team(&alice.node, &id("acme"), &id("ext"), FARTHER.into()).unwrap();
    answering(&alice, "ext");
    assert_eq!(notices(&alice).await, json!([]));
}

#[tokio::test]
async fn nothing_the_silent_node_said_and_no_address_is_in_the_answer() {
    let alice = ready().await;
    for is_back in [false, true] {
        if is_back {
            notify_waiting(&alice.node).await.unwrap();
            answering(&alice, "ext");
        } else {
            failing(&alice, "ext", Duration::hours(24));
        }
        keep_view_of(&alice, "ext", hostile_view());
        let listed = notices(&alice).await;
        assert_eq!(listed[0]["label"], "Ext", "the definition's label");
        assert_eq!(listed[0]["state"], if is_back { "back" } else { "gone" });
        let text = listed.to_string();
        for word in ["stolen", "gnp", "did not answer", "127.0.0.1"] {
            assert!(!text.contains(word), "{word}: {text}");
        }
    }
}

#[tokio::test]
async fn a_guest_is_told_nothing_and_the_owner_on_the_same_node_is() {
    let (alice, _) = with_guest().await;
    // An org with a hosted member takes a team on a node only once that node was read to know such members.
    let now = alice.node.now_text();
    let about = PeerAbout {
        about: Some(agency_core::about::this_node()),
        read_at: Some(now.clone()),
        tried_at: now,
        ..PeerAbout::default()
    };
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &BTreeMap::from([(FAR.to_owned(), about)]))
        .unwrap();
    add_team(&alice, "ext", FAR);
    failing(&alice, "ext", Duration::hours(24));
    let (status, owner) = call(&alice, Method::GET, "/api/me", "alice@example.com", None).await;
    assert_eq!(status, 200, "{owner}");
    assert_eq!(owner["teamNodeNotices"][0]["team"], "ext", "{owner}");
    let (status, guest) = call(&alice, Method::GET, "/api/me", CAROL, None).await;
    assert_eq!(status, 200, "{guest}");
    assert_eq!(guest["account"]["id"], "carol");
    assert!(guest.get("teamNodeNotices").is_none(), "{guest}");
}

/// An org that the node keeps and its account is no member of: another person's.
#[tokio::test]
async fn nothing_is_told_of_another_persons_org() {
    let alice = ready().await;
    let bob = node("bob", memory_runtime().0).await;
    orgs::create(&bob.node, id("other"), "Other".into()).unwrap();
    orgs::add_team(
        &bob.node,
        &id("other"),
        TeamPlace::new(id("far"), "Far", FARTHER),
    )
    .unwrap();
    for version in 1.. {
        let store = bob.node.store();
        let Some(doc) = store.load_org_version(&id("other"), version).unwrap() else {
            break;
        };
        alice.node.store().save_org(&doc).unwrap();
    }
    failing(&alice, "ext", Duration::hours(24));
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("ext"))
        .unwrap()
        .unwrap();
    alice
        .node
        .store()
        .save_replica(&id("other"), &id("far"), &replica)
        .unwrap();
    let kept = alice.node.store().read_orgs().unwrap();
    assert!(kept
        .iter()
        .any(|doc| doc.body.teams().any(|team| team.id == id("far"))));
    let told = team_node_notices(&alice.node).unwrap();
    let orgs: Vec<&str> = told.iter().map(|one| one.org.as_str()).collect();
    assert_eq!(orgs, ["acme"]);
}

#[tokio::test]
async fn a_list_that_cannot_be_read_is_left_out_and_the_rest_of_the_answer_stays() {
    let alice = ready().await;
    std::fs::write(alice.data_dir().join("notified.json"), "[ not a list").unwrap();
    let answer = me(&alice).await;
    assert!(
        answer.get("teamNodeNotices").is_none(),
        "never an empty list: {answer}"
    );
    assert_eq!(answer["account"]["id"], "alice");
}
