//! The owner can follow a single invitation without seeing whom it is for or changing what happens next.
mod common;

use agency_core::{claims, seats};
use agency_proto::claim::ClaimInput;
use agency_proto::clock::{self, Duration};
use agency_proto::seat::Seat;
use common::claims::{call, phone, version, with_a_waiting_claim, DAVE, OWNER};
use common::guests::{with_guest, CAROL};
use common::{alice, body, get, id, joined_bob, Running};
use reqwest::Method;
use serde_json::{json, Value};

const PATH: &str = "/api/orgs/acme/seats/dave/claim-link-status";
const MISSING: &str = "/api/orgs/acme/seats/absent/claim-link-status";
const OTHER_ORG: &str = "/api/orgs/absent/seats/dave/claim-link-status";

fn add_seat(node: &Running) {
    let seat = Seat::new(id("dave"), "Finance").with_relays(vec![id("alice")]);
    seats::add_seat(&node.node, &id("acme"), seat).unwrap();
}

fn invite(node: &Running) -> String {
    let link = claims::seat_invite(&node.node, &id("acme"), id("dave"), DAVE).unwrap();
    link.link.split_once("code=").unwrap().1.to_owned()
}

async fn read(node: &Running, path: &str) -> (u16, Value) {
    call(node, Method::GET, path, OWNER, None, false).await
}

async fn local(node: &Running, path: &str) -> (u16, Value) {
    let response = get(node, path).send().await.unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let (status, value) = body(response).await;
    (status.as_u16(), value)
}

fn absent() -> (u16, Value) {
    (404, json!({"error":"invitation status not found"}))
}

fn unreadable() -> (u16, Value) {
    (500, json!({"error":"could not read invitation status"}))
}

fn state(name: &str, until: &str) -> (u16, Value) {
    (200, json!({"state": name, "until": until}))
}

#[tokio::test]
async fn a_read_exposes_only_the_current_deadline_and_never_spends_or_renews_a_link() {
    let (node, _) = alice().await;
    add_seat(&node);
    assert_eq!(local(&node, PATH).await, (200, json!({"state":"none"})));
    let code = invite(&node);
    let start = node.node.now();
    let end = clock::format(start + Duration::days(7));
    let records = node.node.store().claims().unwrap();
    let current = version(&node);
    node.clock.advance(Duration::days(7) - Duration::seconds(1));
    for _ in 0..2 {
        assert_eq!(local(&node, PATH).await, state("waiting", &end));
    }
    assert!(records == node.node.store().claims().unwrap());
    assert_eq!(current, version(&node));

    let input = ClaimInput::signed(&code, &phone(), "Browser");
    claims::redeem(&node.node, &input, DAVE).await.unwrap();
    let until = clock::format(node.node.now() + Duration::days(7));
    node.clock.advance(Duration::seconds(1));
    assert_eq!(local(&node, PATH).await, state("used", &until));
    node.clock.advance(Duration::days(7) - Duration::seconds(2));
    assert_eq!(local(&node, PATH).await, state("used", &until));
    node.clock.advance(Duration::seconds(1));
    assert_eq!(local(&node, PATH).await, state("ended", &until));
}

#[tokio::test]
async fn expiry_replacement_and_a_returning_seat_follow_the_current_record_only() {
    let (node, _) = alice().await;
    add_seat(&node);
    invite(&node);
    let end = clock::format(node.node.now() + Duration::days(7));
    node.clock.advance(Duration::days(7));
    assert_eq!(local(&node, PATH).await, state("ended", &end));
    invite(&node);
    let next = clock::format(node.node.now() + Duration::days(7));
    assert_eq!(local(&node, PATH).await, state("waiting", &next));
    seats::remove_seat(&node.node, &id("acme"), &id("dave")).unwrap();
    assert_eq!(local(&node, PATH).await, absent());
    add_seat(&node);
    assert_eq!(local(&node, PATH).await, (200, json!({"state":"none"})));
}

#[tokio::test]
async fn a_held_confirmation_stays_used_and_rejection_removes_the_record() {
    let node = with_a_waiting_claim().await;
    let until = clock::format(node.node.now() + Duration::days(7));
    node.root_keys.ask_presence(true);
    claims::confirm_from_client(
        &node.node,
        &id("acme"),
        &id("dave"),
        &phone().public().pairing_code(),
    )
    .await
    .unwrap();
    assert_eq!(read(&node, PATH).await, state("used", &until));
    claims::reject(&node.node, &id("acme"), &id("dave"))
        .await
        .unwrap();
    assert_eq!(read(&node, PATH).await, (200, json!({"state":"none"})));
}

#[tokio::test]
async fn a_confirmed_seat_is_no_longer_open() {
    let node = with_a_waiting_claim().await;
    claims::confirm(
        &node.node,
        &id("acme"),
        &id("dave"),
        &phone().public().pairing_code(),
    )
    .await
    .unwrap();
    assert_eq!(read(&node, PATH).await, absent());
}

#[tokio::test]
async fn a_guest_a_claimant_an_unrelated_sign_in_and_local_access_cannot_tell_seats_apart() {
    let node = with_a_waiting_claim().await;
    for path in [PATH, MISSING, OTHER_ORG] {
        for address in [CAROL, DAVE, "other@example.invalid"] {
            let got = call(&node, Method::GET, path, address, None, false).await;
            assert_eq!(got, absent());
            let head = call(&node, Method::HEAD, path, address, None, true).await;
            assert_eq!(head, (404, Value::Null));
        }
        assert_eq!(local(&node, path).await, absent());
    }
    for path in [MISSING, OTHER_ORG] {
        assert_eq!(read(&node, path).await, absent());
    }
}

#[tokio::test]
async fn lack_of_the_root_key_looks_like_an_absent_seat() {
    let (root, _) = alice().await;
    add_seat(&root);
    let peer = joined_bob(&root).await;
    assert_eq!(local(&peer, PATH).await, absent());
    assert_eq!(local(&peer, MISSING).await, absent());
}

#[tokio::test]
async fn only_the_org_and_seat_ids_are_accepted() {
    let node = with_a_waiting_claim().await;
    for path in [
        PATH.replace("acme", "bad%20id"),
        PATH.replace("dave", "bad%20id"),
        format!("{PATH}?extra=value"),
    ] {
        assert_eq!(read(&node, &path).await.0, 400);
    }
    assert_eq!(
        call(&node, Method::GET, PATH, OWNER, Some(json!({})), false)
            .await
            .0,
        400
    );
    assert_eq!(
        call(&node, Method::HEAD, PATH, OWNER, None, false).await,
        (200, Value::Null)
    );
}

#[tokio::test]
async fn a_bad_record_hides_its_contents_and_never_shortens_the_result() {
    let node = with_a_waiting_claim().await;
    let path = node.data_dir().join("claims").join("unreadable.json");
    std::fs::write(&path, "private data").unwrap();
    assert_eq!(read(&node, PATH).await, unreadable());
    assert_eq!(read(&node, MISSING).await, absent());
    // A guest lookup or a search for an address among the claims would disclose a different refusal.
    for address in [CAROL, DAVE, "other@example.invalid"] {
        assert_eq!(
            call(&node, Method::GET, PATH, address, None, false).await,
            absent()
        );
    }
}

#[tokio::test]
async fn duplicate_records_or_a_confirmed_record_for_an_open_seat_are_inconsistent() {
    let node = with_a_waiting_claim().await;
    let store = node.node.store();
    let (digest, record) = store.claims().unwrap().pop().unwrap();
    store.save_claim("duplicate", &record).unwrap();
    assert_eq!(read(&node, PATH).await, unreadable());
    store.remove_claim("duplicate").unwrap();
    let claims::ClaimState::Redeemed(used) = &record.state else {
        panic!("expected redemption")
    };
    let confirmed = claims::ClaimRecord {
        state: claims::ClaimState::Confirmed(used.clone()),
        ..record
    };
    store.save_claim(&digest, &confirmed).unwrap();
    assert_eq!(read(&node, PATH).await, unreadable());
}

#[tokio::test]
async fn unreadable_deadlines_never_reopen_a_link() {
    let (node, _) = alice().await;
    add_seat(&node);
    invite(&node);
    let store = node.node.store();
    let (digest, record) = store.claims().unwrap().pop().unwrap();
    let broken = claims::ClaimRecord {
        expires_at: "invalid".into(),
        ..record
    };
    store.save_claim(&digest, &broken).unwrap();
    assert_eq!(local(&node, PATH).await, (200, json!({"state":"ended"})));
}

#[tokio::test]
async fn a_busy_version_returns_no_identifiers_and_can_be_read_on_retry() {
    use std::time::Duration as Wait;
    let (node, _) = common::alice_trying_the_versions_for(Wait::from_millis(30)).await;
    add_seat(&node);
    let held = node
        .node
        .store()
        .lock_versions(&id("acme"), true)
        .unwrap()
        .unwrap();
    let answer = tokio::time::timeout(Wait::from_secs(5), local(&node, PATH))
        .await
        .unwrap();
    assert_eq!(answer, (503, json!({"error":"try again in a moment"})));
    drop(held);
    assert_eq!(local(&node, PATH).await, (200, json!({"state":"none"})));
}

#[tokio::test]
async fn a_read_racing_rejection_returns_a_snapshot_or_a_generic_read_error() {
    let node = with_a_waiting_claim().await;
    let until = clock::format(node.node.now() + Duration::days(7));
    let (org, seat) = (id("acme"), id("dave"));
    let (seen, rejected) = tokio::join!(read(&node, PATH), claims::reject(&node.node, &org, &seat));
    rejected.unwrap();
    let none = (200, json!({"state":"none"}));
    assert!([state("used", &until), none.clone(), unreadable()].contains(&seen));
    assert_eq!(read(&node, PATH).await, none);
}

#[tokio::test]
async fn discovery_keeps_link_creation_and_redemption_separate_from_the_new_read() {
    let (node, _) = alice().await;
    let (status, about) = local(&node, "/api/about").await;
    assert_eq!(status, 200);
    let features = about["capabilities"].as_array().unwrap();
    for name in ["claimLinkStatus", "claimLinkMaking", "claimLinks"] {
        assert!(features.contains(&json!(name)));
    }
}

#[tokio::test]
async fn a_broken_definition_is_not_an_absent_seat() {
    let (node, _) = alice().await;
    let org = node.data_dir().join("orgs").join("broken.json");
    std::fs::write(org, "invalid").unwrap();
    let path = PATH.replace("acme", "broken");
    assert_eq!(local(&node, &path).await, unreadable());
}

#[tokio::test]
async fn a_seat_or_org_with_the_same_id_alone_cannot_supply_a_record() {
    let (node, _) = alice().await;
    add_seat(&node);
    invite(&node);
    let store = node.node.store();
    let (digest, record) = store.claims().unwrap().pop().unwrap();
    store.remove_claim(&digest).unwrap();
    for other in [
        claims::ClaimRecord {
            seat: id("other"),
            ..record.clone()
        },
        claims::ClaimRecord {
            org: id("other"),
            ..record
        },
    ] {
        store.save_claim(&digest, &other).unwrap();
        assert_eq!(local(&node, PATH).await, (200, json!({"state":"none"})));
    }
}

#[tokio::test]
async fn the_status_feature_is_optional_and_the_previous_claim_calls_still_work() {
    use agency_proto::about::{About, Capability};
    let (node, _) = with_guest().await;
    let (_, about) = read(&node, "/api/about").await;
    let mut prior: About = serde_json::from_value(about).unwrap();
    prior.capabilities.retain(|name| name != "claimLinkStatus");
    let earlier: About = serde_json::from_value(serde_json::to_value(prior).unwrap()).unwrap();
    assert!(!earlier.lists(Capability::ClaimLinkStatus));
    assert!(earlier.lists(Capability::ClaimLinkMaking));
    assert!(earlier.lists(Capability::ClaimLinks));
    add_seat(&node);
    let path = PATH.strip_suffix("-status").unwrap();
    let (status, made) = call(
        &node,
        Method::POST,
        path,
        OWNER,
        Some(json!({"email":DAVE})),
        true,
    )
    .await;
    assert_eq!(status, 200);
    let code = made["link"]
        .as_str()
        .unwrap()
        .split_once("code=")
        .unwrap()
        .1;
    let input = ClaimInput::signed(code, &phone(), "Browser");
    let body = serde_json::to_value(input).unwrap();
    let (status, claim) = call(&node, Method::POST, "/api/claim", DAVE, Some(body), true).await;
    assert_eq!(status, 200);
    assert_eq!(claim["state"], "waiting");
}
