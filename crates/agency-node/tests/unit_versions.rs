//! A unit's own key (agency#684), on the root's node: it marks a version that key signed and sends it out, and refuses
//! one no delegation signed (as an unknown org), a stale, suspended or too-large one, one on an old version, and one
//! that changes what the key may not. Marking never asks for the root key. A member's node takes the marked version, a
//! joiner checks the root key on the last version it signed, and the history names the unit's key.
mod common;

use agency_core::{
    audit, invites, members, orgs, unit_delegations, unit_versions, units, ErrorKind,
};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::org_units::OrgUnit;
use agency_proto::unit_keys::Delegation;
use agency_proto::{AccountKey, Id, Signed};
use common::{body, id, joined_bob, node, post, put_org_in_units, Running};
use reqwest::StatusCode;
use serde_json::json;

fn acme() -> Id {
    id("acme")
}

fn unit_key() -> AccountKey {
    AccountKey::from_seed([0x52; 32])
}

fn current(running: &Running) -> SignedOrg {
    running.node.store().load_org(&acme()).unwrap()
}

/// alice's org in units, with bob the head of `dev`, a sequencer key on alice's node, and `dev` delegated to bob's key.
async fn delegated() -> (Running, Running) {
    let (alice, _) = common::alice().await;
    let bob = joined_bob(&alice).await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "bob" },
            { "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } },
        ]),
        json!([]),
        &[("alice", "top"), ("bob", "dev")],
        "top",
    );
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let delegation = Delegation {
        unit: id("dev"),
        account: id("bob"),
        public_key: unit_key().public(),
        units: 4,
        agents: 4,
    };
    unit_delegations::set_delegation(&alice.node, &acme(), delegation).unwrap();
    (alice, bob)
}

/// The next version of alice's org, signed by `key` for `dev`, with `edit` made.
fn signed_by(
    alice: &Running,
    key: &AccountKey,
    edit: impl FnOnce(&mut OrgDefinition),
) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    edit(&mut body);
    Signed::sign_unit(body, id("dev"), id("bob"), key).unwrap()
}

fn add_web(body: &mut OrgDefinition) {
    body.units_mut()
        .push(OrgUnit::new(id("web"), "Web").with_parent(Some(id("dev"))));
}

async fn send(alice: &Running, doc: &SignedOrg) -> (StatusCode, serde_json::Value) {
    let path = "/fed/v1/orgs/acme/unit-versions";
    body(
        post(alice, path, &serde_json::to_value(doc).unwrap())
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn the_roots_node_marks_a_unit_signed_version_without_the_root_key() {
    let (alice, _bob) = delegated().await;
    let before = current(&alice).body.version;
    alice.root_keys.refuse(true);
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let kept = current(&alice);
    assert_eq!(kept.body.version, before + 1);
    assert!(kept.sequence.is_some(), "marked");
    assert_eq!(
        serde_json::to_value(&kept).unwrap(),
        answer,
        "answered with what it kept"
    );
    assert_eq!(alice.sequencer_keys.signed(), 1);
}

/// Gives bob's node every version of alice's org it lacks. The version in units is the test's own
/// (`put_org_in_units`), signed with alice's account key: bob's node is given it as it is, and takes the root's and
/// the unit's versions after it.
async fn copy_to(alice: &Running, bob: &Running) {
    let mut version = alice.node.store().load_org(&acme()).unwrap().body.version;
    while version > 1
        && alice
            .node
            .store()
            .load_org_version(&acme(), version)
            .unwrap()
            .body
            .is_in_units()
    {
        version -= 1;
    }
    version += 1;
    let in_units = alice
        .node
        .store()
        .load_org_version(&acme(), version)
        .unwrap();
    bob.replace_kept_version(&in_units);
    while let Some(doc) = alice.node.store().load_org_version(&acme(), version + 1) {
        orgs::receive(&bob.node, doc).await.unwrap();
        version += 1;
    }
}

#[tokio::test]
async fn a_version_no_delegation_signed_is_refused_as_an_unknown_org() {
    let (alice, _bob) = delegated().await;
    let before = current(&alice);
    let other = AccountKey::from_seed([0x53; 32]);
    let (status, _) = send(&alice, &signed_by(&alice, &other, add_web)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "another key");
    let mut body = OrgDefinition::successor_of(&before, alice.node.now_text());
    add_web(&mut body);
    let as_alice = Signed::sign_unit(body, id("dev"), id("alice"), &unit_key()).unwrap();
    let (status, _) = send(&alice, &as_alice).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "the key, as another account");
    let mut marked = signed_by(&alice, &unit_key(), add_web);
    marked.sequence = Some(agency_proto::signed::Sequence {
        signature: "x".into(),
    });
    let (status, _) = send(&alice, &marked).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "a version that comes marked");
    assert_eq!(current(&alice), before);
    assert_eq!(alice.sequencer_keys.signed(), 0, "nothing marked");
}

#[tokio::test]
async fn a_stale_suspended_or_old_version_is_refused_with_its_reason() {
    let (alice, _bob) = delegated().await;
    let fresh = signed_by(&alice, &unit_key(), add_web);
    alice.clock.advance(agency_proto::clock::Duration::seconds(
        unit_versions::MARK_FRESH_SECONDS + 1,
    ));
    let (status, answer) = send(&alice, &fresh).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "stale: {answer}");

    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), true).unwrap();
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "suspended: {answer}");
    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), false).unwrap();

    let first = signed_by(&alice, &unit_key(), add_web);
    let second = signed_by(&alice, &unit_key(), |body| {
        body.units_mut()
            .push(OrgUnit::new(id("api"), "API").with_parent(Some(id("dev"))));
    });
    assert_eq!(send(&alice, &first).await.0, StatusCode::OK);
    let (status, answer) = send(&alice, &second).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "signed on the version before: {answer}"
    );
    assert_eq!(alice.sequencer_keys.signed(), 1);
}

#[tokio::test]
async fn a_change_outside_the_subtree_is_refused_and_nothing_is_kept() {
    let (alice, _bob) = delegated().await;
    let before = current(&alice);
    let renaming = signed_by(&alice, &unit_key(), |body| body.label = "Not Acme".into());
    let (status, answer) = send(&alice, &renaming).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert_eq!(current(&alice), before);
}

#[tokio::test]
async fn a_unit_key_signs_at_most_its_rate() {
    let (alice, _bob) = delegated().await;
    let rename = |n: usize| {
        move |body: &mut OrgDefinition| {
            let web = body
                .units_mut()
                .iter_mut()
                .find(|one| one.id == id("web"))
                .unwrap();
            web.label = format!("Web {n}");
        }
    };
    assert_eq!(
        send(&alice, &signed_by(&alice, &unit_key(), add_web))
            .await
            .0,
        StatusCode::OK
    );
    for n in 1..unit_versions::MARKS_PER_HOUR {
        let version = signed_by(&alice, &unit_key(), rename(n));
        assert_eq!(send(&alice, &version).await.0, StatusCode::OK, "{n}");
    }
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), rename(0))).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{answer}");
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(60 * 60 + 1));
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), rename(0))).await;
    assert_eq!(status, StatusCode::OK, "an hour later: {answer}");
}

#[tokio::test]
async fn a_members_node_takes_the_marked_version_and_the_history_names_the_key() {
    let (alice, bob) = delegated().await;
    send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    copy_to(&alice, &bob).await;
    assert_eq!(current(&bob), current(&alice));
    let history = audit::org_history(&alice.node, &acme(), None).unwrap();
    let last = history.last().unwrap();
    assert_eq!(
        last.signed_by.as_deref(),
        Some(
            format!(
                "key {} of unit dev, marked by the root's node",
                unit_key().public().fingerprint()
            )
            .as_str()
        )
    );
}

#[tokio::test]
async fn a_joiner_checks_the_root_key_on_the_last_version_it_signed() {
    let (alice, _bob) = delegated().await;
    let by_root = current(&alice);
    send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    let link =
        invites::invite(&alice.node, &acme(), None, agency_proto::org::Role::Member).unwrap();
    let code = agency_proto::invite::Invite::parse(&link).unwrap().code;
    let read =
        orgs::read_definition(&alice.node, &acme(), Some(&code), &Default::default(), "/").unwrap();
    assert_eq!(
        read, by_root,
        "the invite's read answers the root's last version"
    );

    let carol = common::joined(&alice, node("carol", common::memory_runtime().0).await).await;
    assert_eq!(current(&carol).body.version, current(&alice).body.version);
}

#[tokio::test]
async fn removing_a_delegated_unit_or_member_names_the_delegation_and_writes_nothing() {
    let (alice, _bob) = delegated().await;
    let ops = OrgUnit::new(id("ops"), "Ops").with_parent(Some(id("top")));
    units::add(&alice.node, &acme(), ops).unwrap();
    let delegation = Delegation {
        unit: id("ops"),
        account: id("alice"),
        public_key: AccountKey::from_seed([0x54; 32]).public(),
        units: 1,
        agents: 1,
    };
    unit_delegations::set_delegation(&alice.node, &acme(), delegation).unwrap();
    let no_head = units::UnitChange {
        head: Some(None),
        ..Default::default()
    };
    units::change(&alice.node, &acme(), &id("dev"), no_head).unwrap();
    let before = current(&alice);
    let unit = units::remove(&alice.node, &acme(), &id("ops")).unwrap_err();
    let member = members::remove_member(&alice.node, &acme(), &id("bob")).unwrap_err();
    for (refused, unit) in [(unit, "ops"), (member, "dev")] {
        assert_eq!(refused.kind, ErrorKind::Conflict, "{refused}");
        let named = format!("unit-key-remove --org acme --unit {unit}");
        assert!(refused.to_string().contains(&named), "{refused}");
    }
    assert_eq!(current(&alice), before);
    unit_delegations::remove_delegation(&alice.node, &acme(), &id("ops")).unwrap();
    units::remove(&alice.node, &acme(), &id("ops")).unwrap();
}

#[tokio::test]
async fn a_version_larger_than_a_unit_key_may_sign_is_refused_before_it_is_read() {
    let (alice, _bob) = delegated().await;
    let large = signed_by(&alice, &unit_key(), |body| {
        let label = "w".repeat(unit_versions::MAX_MARKED_BYTES);
        body.units_mut()
            .push(OrgUnit::new(id("web"), label).with_parent(Some(id("dev"))));
    });
    let (status, answer) = send(&alice, &large).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    let limit = format!("at most {} bytes", unit_versions::MAX_MARKED_BYTES);
    assert!(answer.to_string().contains(&limit), "{answer}");
}

#[tokio::test]
async fn a_node_that_is_not_the_root_marks_nothing() {
    let (alice, bob) = delegated().await;
    copy_to(&alice, &bob).await;
    let before = current(&bob);
    let (status, answer) = send(&bob, &signed_by(&bob, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    assert_eq!(current(&bob), before);
    assert_eq!(bob.sequencer_keys.signed(), 0);
}

#[tokio::test]
async fn the_history_reads_a_unit_signed_version_with_the_whole_rule() {
    let (alice, _bob) = delegated().await;
    send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    let marked = current(&alice);
    let other = AccountKey::from_seed([0x55; 32]);
    let badly_marked = SignedOrg {
        sequence: Some(agency_proto::signed::Sequence {
            signature: other.sign(&agency_proto::unit_keys::sequence_text(&marked)),
        }),
        ..marked
    };
    alice.replace_kept_version(&badly_marked);
    let history = audit::org_history(&alice.node, &acme(), None).unwrap();
    let last = history.last().unwrap();
    assert_eq!(
        last.signed_by, None,
        "marked by a key that is not the org's sequencer key"
    );
    assert_eq!(last.signature, Some(audit::SignatureCheck::Invalid));
}
