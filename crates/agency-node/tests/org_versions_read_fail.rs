//! The history of an org's versions is read whole or the read fails (agency#2905): a version this node kept and cannot
//! read is never taken for one it did not keep. What reads the history to decide something does not decide on it, and
//! what shows it fails; a version this node did not keep is what it was before: nothing is known of it. The push decides
//! nothing by it: its pass goes on, tells nothing of such a version, and names it for the log.
mod common;

use agency_core::agent_unit_changes::apply_as_agent;
use agency_core::audit::{org_history_page, HistoryQuery};
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::devices::add_device;
use agency_core::invites::{accept_join, invite, invite_for_seat};
use agency_core::members::remove_member_to_seat;
use agency_core::orgs::{self, move_team};
use agency_core::push::notify_waiting;
use agency_core::push_versions::UnreadVersion;
use agency_core::reorganize::Reorganization;
use agency_core::seats;
use agency_core::unit_take_back::plan;
use agency_core::{client, recovery, ErrorKind};
use agency_proto::clock::Duration;
use agency_proto::invite::{Invite, JoinRequest};
use agency_proto::org::Role;
use agency_proto::root_change::RootAnswer;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Kind, Signed};
use common::agent_unit::{acme, agent_key, delegated_on_two_nodes};
use common::{alice, id, memory_runtime, node, signed_answer, Running};
use std::path::PathBuf;

const BROKEN: &str = "{ not a version";
const ELSEWHERE: &str = "http://127.0.0.1:9";

fn version_file(alice: &Running, version: u64) -> PathBuf {
    alice
        .data_dir()
        .join("orgs/acme.history")
        .join(format!("{version:06}.json"))
}

/// Makes the kept copy of `version` one that cannot be read, and gives where it is.
fn break_version(alice: &Running, version: u64) -> PathBuf {
    let path = version_file(alice, version);
    assert!(path.is_file(), "version {version} was kept");
    std::fs::write(&path, BROKEN).unwrap();
    path
}

fn newest(alice: &Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version
}

fn says_it_could_not_be_read(error: &agency_core::Error) {
    assert!(error.message.contains("could not be read"), "{error:?}");
    assert!(!error.message.contains("not a version"), "{error:?}");
}

/// The team moves away and back, and an envelope made before: a decision that reads the history behind it.
async fn with_an_envelope_made_before_a_move(
) -> (Running, agency_proto::Signed<agency_proto::Envelope>) {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    let made_before = signed_answer(&alice, &phone, "r-1", "a");
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    (alice, made_before)
}

#[tokio::test]
async fn a_decision_is_not_judged_by_a_version_of_the_history_that_cannot_be_read() {
    let (alice, made_before) = with_an_envelope_made_before_a_move().await;
    let path = break_version(&alice, newest(&alice) - 1);

    let error = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap_err();

    assert_eq!(error.kind, ErrorKind::Unavailable, "{error:?}");
    assert!(error.message.contains("send it again"), "{error:?}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), BROKEN);
    assert!(
        !alice.data_dir().join("applied.json").exists(),
        "nothing was applied"
    );
}

#[tokio::test]
async fn a_version_of_the_history_this_node_did_not_keep_refuses_nothing_as_before() {
    let (alice, made_before) = with_an_envelope_made_before_a_move().await;
    std::fs::remove_file(version_file(&alice, newest(&alice) - 1)).unwrap();

    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), made_before)
        .await
        .unwrap();

    assert_eq!(accepted, Accepted::Applied);
}

#[tokio::test]
async fn the_org_a_client_reads_fails_while_a_version_its_recovery_key_is_dated_by_cannot_be_read()
{
    let (alice, _) = alice().await;
    recovery::add(
        &alice.node,
        &id("acme"),
        AccountKey::from_seed([0x31; 32]).public(),
    )
    .unwrap();
    assert!(client::me(&alice.node).is_ok());
    break_version(&alice, 1);

    let error = client::me(&alice.node).unwrap_err();

    says_it_could_not_be_read(&error);
}

#[tokio::test]
async fn the_history_of_an_org_fails_while_a_version_cannot_be_read_and_is_no_entry_that_says_none_was_kept(
) {
    let (alice, _) = alice().await;
    recovery::add(
        &alice.node,
        &id("acme"),
        AccountKey::from_seed([0x31; 32]).public(),
    )
    .unwrap();
    let all = HistoryQuery::all(None);
    let before = org_history_page(&alice.node, &id("acme"), &all).unwrap();
    assert!(before.entries.iter().all(|entry| entry.is_kept));
    break_version(&alice, 1);

    let Err(error) = org_history_page(&alice.node, &id("acme"), &all) else {
        panic!("the history was read with a version that cannot be read");
    };

    says_it_could_not_be_read(&error);
    std::fs::remove_file(version_file(&alice, 1)).unwrap();
    let page = org_history_page(&alice.node, &id("acme"), &all).unwrap();
    assert!(
        !page.entries[0].is_kept,
        "a version not kept is an entry that says so"
    );
}

#[tokio::test]
async fn a_version_is_not_taken_again_or_answered_as_taken_while_its_kept_copy_cannot_be_read() {
    let (alice, _) = alice().await;
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    orgs::receive(&alice.node, current.clone()).await.unwrap();
    let path = break_version(&alice, current.body.version);

    let error = orgs::receive(&alice.node, current).await.unwrap_err();

    says_it_could_not_be_read(&error);
    assert_eq!(std::fs::read_to_string(path).unwrap(), BROKEN);
}

/// The agent `scout` of unit `dev` hires `name` on its own node: a version its unit key signs.
async fn hired(bob: &Running, name: &str) {
    let hiring: Reorganization = serde_json::from_value(
        serde_json::json!({ "agents": [{ "id": name, "label": name, "unit": "dev" }] }),
    )
    .unwrap();
    let sent = apply_as_agent(
        &bob.node,
        &acme(),
        &id("dev"),
        &id("scout"),
        &agent_key(),
        None,
        &hiring,
    )
    .await;
    assert!(sent.is_ok(), "{sent:?}");
}

#[tokio::test]
async fn a_take_back_is_not_planned_from_the_version_before_one_that_cannot_be_read() {
    let (alice, bob) = delegated_on_two_nodes(5, 0).await;
    hired(&bob, "w1").await;
    hired(&bob, "w2").await;
    let signed_by_the_unit = newest(&alice);
    orgs::amend(&alice.node, &acme(), |body| {
        body.label = "Acme, Inc.".into();
        Ok(())
    })
    .unwrap();
    break_version(&alice, signed_by_the_unit);

    let Err(error) = plan(&alice.node, &acme(), &id("dev"), None) else {
        panic!("a plan was made with a version that cannot be read");
    };

    says_it_could_not_be_read(&error);
    let Err(named) = plan(&alice.node, &acme(), &id("dev"), Some(signed_by_the_unit)) else {
        panic!("a plan was made back to a version that cannot be read");
    };
    assert_eq!(named.kind, ErrorKind::Internal, "not NotFound: {named:?}");
    says_it_could_not_be_read(&named);
}

#[tokio::test]
async fn a_take_back_to_a_version_this_node_did_not_keep_is_not_found_as_before() {
    let (alice, bob) = delegated_on_two_nodes(5, 0).await;
    hired(&bob, "w1").await;
    let version = newest(&alice) - 1;
    std::fs::remove_file(version_file(&alice, version)).unwrap();

    let Err(error) = plan(&alice.node, &acme(), &id("dev"), Some(version)) else {
        panic!("a plan was made back to a version that is not kept");
    };

    assert_eq!(error.kind, ErrorKind::NotFound, "{error:?}");
}

/// Alice's org with the seat `carol`, which bob took by a claim link: the version before his join has the seat.
async fn with_a_seat_taken_by_bob() -> Running {
    let (alice, _) = alice().await;
    let seat = Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &acme(), seat).unwrap();
    let link = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    agency_core::invites::join(&bob.node, &link, |_| true)
        .await
        .unwrap();
    assert!(alice
        .node
        .store()
        .load_org(&acme())
        .unwrap()
        .unwrap()
        .body
        .seats
        .is_empty());
    alice
}

#[tokio::test]
async fn a_member_is_not_turned_back_into_a_seat_from_the_members_data_while_a_version_cannot_be_read(
) {
    let alice = with_a_seat_taken_by_bob().await;
    let before = newest(&alice);
    break_version(&alice, before - 1);

    let Err(error) = remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[]) else {
        panic!("the member was removed with the history of the seat unreadable");
    };

    says_it_could_not_be_read(&error);
    assert_eq!(newest(&alice), before, "no version was signed");
}

#[tokio::test]
async fn a_seat_no_kept_version_has_is_the_members_data_as_before() {
    let alice = with_a_seat_taken_by_bob().await;
    std::fs::remove_file(version_file(&alice, newest(&alice) - 1)).unwrap();

    let removed = remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[]).unwrap();

    assert!(removed
        .doc
        .body
        .seats
        .iter()
        .any(|one| one.id == id("carol")));
}

#[tokio::test]
async fn a_join_asked_again_is_not_answered_with_a_later_version_while_the_one_that_added_it_cannot_be_read(
) {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let signed = |at: String| {
        let request = JoinRequest {
            org: acme(),
            code: Invite::parse(&link).unwrap().code,
            account: id("bob"),
            label: "Bob".into(),
            public_key: bob.node.key().public(),
            at,
        };
        Signed::sign(Kind::Join, request, id("bob"), bob.node.key()).unwrap()
    };
    let first = accept_join(&alice.node, &acme(), signed(alice.node.now_text()))
        .await
        .unwrap();
    let RootAnswer::Signed(added) = first else {
        panic!("signed at once: {first:?}")
    };
    orgs::amend(&alice.node, &acme(), |body| {
        body.label = "Acme Inc".into();
        Ok(())
    })
    .unwrap();
    break_version(&alice, added.body.version);

    let Err(error) = accept_join(&alice.node, &acme(), signed(alice.node.now_text())).await else {
        panic!("answered with a version that is not the one that added bob");
    };

    says_it_could_not_be_read(&error);
}

/// Alice's org with `count` more versions, the label of each one number.
fn with_versions(alice: &Running, count: u64) {
    for number in 0..count {
        orgs::amend(&alice.node, &acme(), |body| {
            body.label = format!("Acme {number}");
            Ok(())
        })
        .unwrap();
    }
}

/// The versions of `acme` that a push pass could not read.
async fn unread(alice: &Running) -> Vec<u64> {
    let pass = notify_waiting(&alice.node).await.unwrap();
    let of_acme = |one: &UnreadVersion| one.org == acme();
    assert!(pass.unread.iter().all(of_acme), "{pass:?}");
    pass.unread.iter().map(|one| one.version).collect()
}

#[tokio::test]
async fn the_push_pass_goes_on_and_names_a_recent_version_that_cannot_be_read() {
    let (alice, _) = alice().await;
    with_versions(&alice, 3);
    assert!(unread(&alice).await.is_empty());
    let version = newest(&alice) - 1;
    break_version(&alice, version);

    assert_eq!(unread(&alice).await, [version]);
}

#[tokio::test]
async fn the_push_pass_names_the_version_before_the_ones_it_considers_when_it_cannot_be_read() {
    let (alice, _) = alice().await;
    with_versions(&alice, 205);
    assert!(unread(&alice).await.is_empty());
    // It considers the newest 200 and compares the oldest with the version before them.
    let version = newest(&alice) - 201;
    break_version(&alice, version);

    assert_eq!(unread(&alice).await, [version]);
}

/// The team moves away from alice's node, in the version after the one that placed it here.
async fn with_a_team_moved_away() -> (Running, agency_proto::Signed<agency_proto::Envelope>) {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    let made_after = signed_answer(&alice, &phone, "r-1", "a");
    (alice, made_after)
}

#[tokio::test]
async fn a_team_is_not_taken_for_one_that_never_moved_while_a_version_before_its_move_cannot_be_read(
) {
    let (alice, made_after) = with_a_team_moved_away().await;
    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), made_after.clone())
        .await
        .unwrap_err();
    assert_eq!(
        refused.code,
        Some(agency_proto::refusal::RefusalCode::TeamMovedAway)
    );
    break_version(&alice, newest(&alice) - 1);

    let error = accept_envelope(&alice.node, &id("acme"), &id("app"), made_after)
        .await
        .unwrap_err();

    assert_eq!(
        error.code, None,
        "no teamMovedAway, and no applying: {error:?}"
    );
    says_it_could_not_be_read(&error);
    says_it_could_not_be_read(
        &alice
            .node
            .team_moved_to(&id("acme"), &id("app"))
            .unwrap_err(),
    );
}

#[tokio::test]
async fn status_says_it_could_not_tell_whether_a_team_moved_while_a_version_cannot_be_read() {
    let (alice, _) = with_a_team_moved_away().await;
    let moved = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&moved.stdout).contains("moved to"),
        "{moved:?}"
    );
    break_version(&alice, newest(&alice) - 1);

    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();

    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        said.contains("whether it moved away could not be told"),
        "{said}"
    );
}

#[tokio::test]
async fn a_new_version_is_not_published_while_the_version_before_it_cannot_be_read() {
    let (alice, _) = alice().await;
    let before = newest(&alice);
    break_version(&alice, before);

    let error = orgs::amend(&alice.node, &acme(), |body| {
        body.label = "Acme, Inc.".into();
        Ok(())
    })
    .unwrap_err();

    says_it_could_not_be_read(&error);
}
