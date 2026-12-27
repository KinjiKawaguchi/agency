//! A team's node takes no envelope that was made before the team came to it: such an envelope was made for the
//! node the team ran on before, which received it and may have applied it, and this node cannot know. A version
//! that does not move the team changes nothing.
mod common;

use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::devices::add_device;
use agency_core::orgs::{amend, move_team};
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::refusal::RefusalCode;
use agency_proto::AccountKey;
use common::{alice, alice_placed_elsewhere, id, signed_answer, Running};

const ELSEWHERE: &str = "http://127.0.0.1:9";

async fn with_phone() -> (Running, AccountKey) {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    (alice, phone)
}

/// The team moves away and back: its place now names this node again, from a version made a minute ago.
fn move_away_and_back(alice: &Running) {
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    alice.clock.advance(Duration::minutes(1));
}

#[tokio::test]
async fn an_envelope_made_before_the_team_came_to_this_node_is_refused() {
    let (alice, phone) = with_phone().await;
    let made_before = signed_answer(&alice, &phone, "r-1", "a");
    move_away_and_back(&alice);

    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest, "{refused:?}");
    assert_eq!(refused.code, Some(RefusalCode::EnvelopeBeforeTeamHere));
    assert!(
        refused.message.contains("before the team came"),
        "{refused:?}"
    );
}

#[tokio::test]
async fn an_envelope_made_after_the_team_came_is_applied() {
    let (alice, phone) = with_phone().await;
    move_away_and_back(&alice);
    let made_after = signed_answer(&alice, &phone, "r-1", "a");

    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), made_after)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied);
}

#[tokio::test]
async fn a_version_that_does_not_move_the_team_refuses_nothing() {
    let (alice, phone) = with_phone().await;
    let made_before = signed_answer(&alice, &phone, "r-1", "a");
    alice.clock.advance(Duration::minutes(1));
    amend(&alice.node, &id("acme"), |body| {
        body.label = "Acme, Inc.".into();
        Ok(())
    })
    .unwrap();

    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied);
}

#[tokio::test]
async fn a_version_that_only_spells_the_place_another_way_is_no_move() {
    // The team was never placed on this node's origins, which is the case where a spelling decides whether a version
    // moved the team.
    let (alice, _) = alice_placed_elsewhere("https://elsewhere.example.net").await;
    // This node is reached as agency.example.com, where the versions below place the team.
    alice
        .node
        .update_config(|config| config.url = "https://agency.example.com".into())
        .unwrap();
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(
        &alice.node,
        &id("acme"),
        &id("app"),
        "https://Agency.Example.com".into(),
    )
    .unwrap();
    alice.clock.advance(Duration::minutes(1));
    let made_between = signed_answer(&alice, &phone, "r-1", "a");
    alice.clock.advance(Duration::minutes(1));
    move_team(
        &alice.node,
        &id("acme"),
        &id("app"),
        "https://agency.example.com:443".into(),
    )
    .unwrap();
    alice.clock.advance(Duration::minutes(1));

    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), made_between)
        .await
        .unwrap();
    assert_eq!(
        accepted,
        Accepted::Applied,
        "the same origin, written another way"
    );
}

const RENAMED: &str = "http://127.0.0.1:7";

#[tokio::test]
async fn a_version_that_renames_this_nodes_own_origin_is_no_move_and_an_envelope_made_before_is_taken(
) {
    let (alice, phone) = with_phone().await;
    let made_before = signed_answer(&alice, &phone, "r-1", "a");
    // The node is reached by another origin from now on (its `url` changes), and the root moves the team's place
    // to it: the same node under a new name.
    alice.clock.advance(Duration::minutes(1));
    alice
        .node
        .update_config(|config| config.url = RENAMED.into())
        .unwrap();
    move_team(&alice.node, &id("acme"), &id("app"), RENAMED.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));

    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied, "the team never left this node");
}

#[tokio::test]
async fn a_move_to_another_node_is_still_refused_after_this_nodes_origin_was_renamed() {
    let (alice, phone) = with_phone().await;
    let made_before = signed_answer(&alice, &phone, "r-1", "a");
    alice.clock.advance(Duration::minutes(1));
    alice
        .node
        .update_config(|config| config.url = RENAMED.into())
        .unwrap();
    // The team goes to another node, and then comes back to this node under its new name.
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), RENAMED.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));

    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap_err();
    assert!(
        refused.message.contains("before the team came"),
        "{refused:?}"
    );
}

#[tokio::test]
async fn an_origin_this_node_was_never_configured_with_is_another_node() {
    let (alice, phone) = with_phone().await;
    let made_before = signed_answer(&alice, &phone, "r-1", "a");
    alice.clock.advance(Duration::minutes(1));
    // The place names an origin that was never this node's, and then this node's own again.
    move_team(&alice.node, &id("acme"), &id("app"), RENAMED.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    alice.clock.advance(Duration::minutes(1));

    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap_err();
    assert!(
        refused.message.contains("before the team came"),
        "{refused:?}"
    );
}

/// The walk back through the team's versions stops at one older than any envelope can be: a version before it is
/// never read, so one this node kept and cannot read stops nothing.
#[tokio::test]
async fn a_version_older_than_any_envelope_can_be_stops_the_walk_back() {
    let (alice, phone) = with_phone().await;
    alice
        .clock
        .advance(Duration::seconds(agency_proto::envelope::MAX_AGE_SECONDS) + Duration::hours(1));
    amend(&alice.node, &id("acme"), |body| {
        body.label = "Acme, Inc.".into();
        Ok(())
    })
    .unwrap();
    let current = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    // Kept, and cannot be read: the version before the one the walk stops at.
    let unreadable = alice
        .data_dir()
        .join("orgs")
        .join("acme.history")
        .join(format!("{:06}.json", current - 2));
    assert!(unreadable.exists(), "{unreadable:?}");
    std::fs::write(&unreadable, "{ not a version").unwrap();

    let made_now = signed_answer(&alice, &phone, "r-1", "a");
    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), made_now)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied);
}
