//! A unit's own key (agency#684), on the root's node: it marks a version that key signed and sends it out, and refuses
//! one no delegation signed (as an unknown org), a stale, suspended or too-large one, one on an old version, and one
//! that changes what the key may not. Marking never asks for the root key. A member's node takes the marked version, a
//! joiner checks the root key on the last version it signed, and the history names the unit's key.
mod common;

use agency_core::ports::{SequencerKeys, UnitMark};
use agency_core::{
    audit, invites, members, orgs, unit_delegations, unit_versions, units, ErrorKind,
};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::org_units::{Agent, OrgUnit};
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
    running.node.store().load_org(&acme()).unwrap().unwrap()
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
    let mut version = alice
        .node
        .store()
        .load_org(&acme())
        .unwrap()
        .unwrap()
        .body
        .version;
    while version > 1
        && alice
            .node
            .store()
            .load_org_version(&acme(), version)
            .unwrap()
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
        .unwrap()
        .unwrap();
    bob.replace_kept_version(&in_units);
    while let Some(doc) = alice
        .node
        .store()
        .load_org_version(&acme(), version + 1)
        .unwrap()
    {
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

/// A version is marked up to five minutes after it was signed: the edge of the window is still in it.
#[tokio::test]
async fn a_version_signed_five_minutes_before_is_still_marked() {
    let (alice, _bob) = delegated().await;
    let signed = signed_by(&alice, &unit_key(), add_web);
    alice
        .clock
        .advance(agency_proto::clock::Duration::minutes(5));
    let (status, answer) = send(&alice, &signed).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(alice.sequencer_keys.signed(), 1);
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
    let ahead = signed_by(&alice, &unit_key(), |body| {
        add_web(body);
        body.at = agency_proto::clock::format(
            alice.node.now() + agency_proto::clock::Duration::minutes(10),
        );
    });
    let (status, answer) = send(&alice, &ahead).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "signed ahead of this node's time: {answer}"
    );
    assert!(
        answer.to_string().contains("from this node's time"),
        "{answer}"
    );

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
    assert!(answer.get("sequence").is_none(), "{answer}");
    assert_eq!(current(&alice), before);
    assert_eq!(
        alice.sequencer_keys.signed(),
        0,
        "a version that is refused is never marked"
    );
    assert!(alice.node.store().unit_marks(&acme()).unwrap().is_empty());
}

#[tokio::test]
async fn a_persons_unit_key_has_no_limit_of_versions_an_hour() {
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
    // Past the 30 an hour a person's key was once held to: a delegation carries no limit on counts (agency#4216).
    for n in 1..=40 {
        let version = signed_by(&alice, &unit_key(), rename(n));
        assert_eq!(send(&alice, &version).await.0, StatusCode::OK, "{n}");
    }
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
                "bob, with key {} of unit dev, marked by the root's node",
                unit_key().public().fingerprint()
            )
            .as_str()
        )
    );
    let signer = last.signer.as_ref().unwrap();
    assert_eq!(signer.key, agency_proto::history::SignerKey::Unit);
    assert_eq!(signer.member, Some(id("bob")));
    assert!(signer.name.is_some(), "{signer:?}");
}

/// The definition an invite's read answers, read on a thread of its own and waited for at most five seconds: a node
/// that kept walking back over the same version fails the test instead of hanging it (its thread is left behind).
fn read_for_invite(alice: &Running, code: &str) -> agency_core::Result<SignedOrg> {
    let (node, code) = (alice.node.clone(), code.to_owned());
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(orgs::read_definition(
            &node,
            &acme(),
            Some(&code),
            &Default::default(),
            "/",
        ));
    });
    answer
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("answered within five seconds")
}

#[tokio::test]
async fn a_joiner_checks_the_root_key_on_the_last_version_it_signed() {
    let (alice, _bob) = delegated().await;
    let by_root = current(&alice);
    send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    let link =
        invites::invite(&alice.node, &acme(), None, agency_proto::org::Role::Member).unwrap();
    let code = agency_proto::invite::Invite::parse(&link).unwrap().code;
    let read = read_for_invite(&alice, &code).unwrap();
    assert_eq!(
        read, by_root,
        "the invite's read answers the root's last version"
    );

    let carol = common::joined(&alice, node("carol", common::memory_runtime().0).await).await;
    assert_eq!(current(&carol).body.version, current(&alice).body.version);
}

/// The version the joiner checks the root key on is the last one the root key signed: one this node kept and cannot read
/// is an error, and is not taken for the end of the history, which would answer the unit-signed newest version.
#[tokio::test]
async fn an_invites_read_fails_while_the_last_root_version_cannot_be_read() {
    let (alice, _bob) = delegated().await;
    let by_root = current(&alice);
    send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    let link =
        invites::invite(&alice.node, &acme(), None, agency_proto::org::Role::Member).unwrap();
    let code = agency_proto::invite::Invite::parse(&link).unwrap().code;
    let path = alice
        .data_dir()
        .join("orgs/acme.history")
        .join(format!("{:06}.json", by_root.body.version));
    std::fs::write(&path, "{ not a version").unwrap();

    let error = read_for_invite(&alice, &code).unwrap_err();

    assert!(error.message.contains("could not be read"), "{error:?}");
    std::fs::remove_file(&path).unwrap();
    let read = read_for_invite(&alice, &code).unwrap();
    assert_eq!(
        read,
        current(&alice),
        "a version not kept ends the walk, as before"
    );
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

/// Marks this node made before, at `ago` seconds each, as the index keeps them.
fn marked_before(alice: &Running, unit: &str, count: usize, ago: impl Fn(usize) -> i64) {
    let since =
        agency_proto::clock::format(alice.node.now() - agency_proto::clock::Duration::days(2));
    for n in 0..count {
        let at = agency_proto::clock::format(
            alice.node.now() - agency_proto::clock::Duration::seconds(ago(n)),
        );
        let mark = UnitMark::new(n as u64, id(unit), at);
        alice
            .node
            .store()
            .add_unit_mark(&acme(), &mark, &since)
            .unwrap();
    }
}

#[tokio::test]
async fn neither_a_persons_unit_key_nor_an_org_has_a_limit_of_versions_a_day() {
    let (alice, _bob) = delegated().await;
    // Spread over the day, each more than an hour ago: 200 of the key's and 600 more of the org's.
    marked_before(&alice, "dev", 200, |n| 2 * 60 * 60 + n as i64 * 60);
    marked_before(&alice, "other", 600, |n| 2 * 60 * 60 + n as i64 * 30);
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[tokio::test]
async fn a_key_asks_the_mark_path_at_most_its_requests_an_hour() {
    let (alice, _bob) = delegated().await;
    let stale = signed_by(&alice, &unit_key(), add_web);
    alice.clock.advance(agency_proto::clock::Duration::hours(1));
    for n in 0..unit_versions::REQUESTS_PER_HOUR {
        assert_eq!(send(&alice, &stale).await.0, StatusCode::BAD_REQUEST, "{n}");
    }
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{answer}");
}

#[tokio::test]
async fn a_hidden_character_or_a_reserved_name_is_refused_and_nothing_is_marked() {
    let (alice, _bob) = delegated().await;
    let before = current(&alice);
    let hidden = signed_by(&alice, &unit_key(), |body| {
        body.units_mut()
            .push(OrgUnit::new(id("web"), "Web\u{202E}gnp").with_parent(Some(id("dev"))));
    });
    let (status, answer) = send(&alice, &hidden).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    let reserved = signed_by(&alice, &unit_key(), |body| {
        let mut agents = body.agents().to_vec();
        agents.push(Agent::new(id("owner"), "Owner", Some(id("dev"))));
        *body = body.clone().with_agents(agents);
    });
    let (status, answer) = send(&alice, &reserved).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(answer.to_string().contains("reserves"), "{answer}");
    assert_eq!(current(&alice), before);
    assert_eq!(alice.sequencer_keys.signed(), 0);
}

#[tokio::test]
async fn a_sequencer_key_that_cannot_be_read_fails_the_mark_and_holds_nothing() {
    let (alice, _bob) = delegated().await;
    let before = current(&alice);
    alice
        .sequencer_keys
        .set_unreadable(Some("interaction is not allowed"));
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{answer}");
    assert!(
        answer.to_string().contains("interaction is not allowed"),
        "{answer}"
    );
    assert_eq!(current(&alice), before, "nothing kept");
    // The same again at once: the lock was never held, so it is the key that is refused and not the org's versions.
    let (again, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(again, StatusCode::INTERNAL_SERVER_ERROR, "{answer}");
    assert!(
        answer.to_string().contains("interaction is not allowed"),
        "{answer}"
    );
    alice.sequencer_keys.set_unreadable(None);
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[tokio::test]
async fn a_key_found_unreadable_is_refused_before_the_orgs_versions_are_taken() {
    let (alice, _bob) = delegated().await;
    /// Lets the waiting signature go when the test ends, however it ends: a failed assertion must not leave a thread waiting.
    struct Release(std::sync::Arc<agency_adapters::memory::MemorySequencerKeys>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.release_signing();
        }
    }
    let _release = Release(alice.sequencer_keys.clone());
    alice.sequencer_keys.hold_signing();
    let (node, first) = (alice.node.clone(), signed_by(&alice, &unit_key(), add_web));
    let marking = tokio::task::spawn_blocking(move || unit_versions::mark(&node, &acme(), first));
    // The first mark is in its signature, so it holds the org's versions.
    for _ in 0..1000 {
        if alice.sequencer_keys.waiting() == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(
        alice.sequencer_keys.waiting(),
        1,
        "the first mark is signing"
    );
    alice
        .sequencer_keys
        .set_unreadable(Some("interaction is not allowed"));
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "the key is refused, and the org's versions are not waited for: {answer}"
    );
    assert!(
        answer.to_string().contains("interaction is not allowed"),
        "{answer}"
    );
    alice.sequencer_keys.release_signing();
    marking.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_sequencer_key_that_is_not_here_says_where_it_may_be() {
    let (alice, _bob) = delegated().await;
    let kept = current(&alice).body.root.sequencer.unwrap();
    alice
        .sequencer_keys
        .set_absence_hint("; look in the file store");
    alice.sequencer_keys.remove(&acme(), &kept).unwrap();
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{answer}");
    assert!(
        answer
            .to_string()
            .contains("keeps no sequencer key of org acme; look in the file store"),
        "{answer}"
    );
}

#[tokio::test]
async fn a_key_that_fails_to_sign_after_it_was_read_releases_the_lock() {
    let (alice, _bob) = delegated().await;
    alice
        .sequencer_keys
        .set_sign_failure(Some("the keychain went away"));
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{answer}");
    assert!(
        answer.to_string().contains("the keychain went away"),
        "{answer}"
    );
    let (again, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_ne!(
        again,
        StatusCode::SERVICE_UNAVAILABLE,
        "the lock was released: {answer}"
    );
    alice.sequencer_keys.set_sign_failure(None);
    let (status, answer) = send(&alice, &signed_by(&alice, &unit_key(), add_web)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[tokio::test]
async fn setting_the_sequencer_key_again_keeps_only_the_second() {
    let (alice, _bob) = delegated().await;
    assert_eq!(alice.sequencer_keys.count(), 1);
    let first = current(&alice).body.root.sequencer.unwrap();
    let signed = unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let second = signed.body.root.sequencer.unwrap();
    assert_ne!(first, second);
    assert_eq!(
        alice.sequencer_keys.count(),
        1,
        "only the key a version names"
    );
    assert!(alice.sequencer_keys.holds(&acme(), &second));
    assert!(!alice.sequencer_keys.holds(&acme(), &first));
}

#[tokio::test]
async fn a_version_that_is_not_written_leaves_no_new_sequencer_key() {
    let (alice, _bob) = delegated().await;
    let kept = current(&alice).body.root.sequencer.unwrap();
    alice.root_keys.refuse(true);
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap_err();
    assert_eq!(alice.sequencer_keys.count(), 1, "the new key was removed");
    assert!(
        alice.sequencer_keys.holds(&acme(), &kept),
        "the old one still signs"
    );
}

#[tokio::test]
async fn a_node_takes_no_unit_signed_version_before_its_lock_without_the_mark() {
    let (alice, bob) = delegated().await;
    copy_to(&alice, &bob).await;
    let unmarked = signed_by(&bob, &unit_key(), add_web);
    let refused = orgs::receive(&bob.node, unmarked.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused}");
    let other = AccountKey::from_seed([0x56; 32]);
    let badly = agency_proto::unit_keys::mark(unmarked, &other);
    let refused = orgs::receive(&bob.node, badly).await.unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::NotFound,
        "marked by another key: {refused}"
    );
}

#[tokio::test]
async fn the_history_says_what_the_root_set_and_removed_of_the_unit_keys() {
    let (alice, _bob) = delegated().await;
    unit_delegations::remove_delegation(&alice.node, &acme(), &id("dev")).unwrap();
    let history = audit::org_history(&alice.node, &acme(), None).unwrap();
    let words: Vec<&String> = history
        .iter()
        .rev()
        .take(3)
        .flat_map(|one| &one.changes)
        .collect();
    let set = format!(
        "set the key of unit dev for bob (pairing code {}, at most 4 units below it, at most 4 agents in it)",
        unit_key().public().pairing_code()
    );
    for said in [
        "set the sequencer key",
        set.as_str(),
        "remove the key of unit dev",
    ] {
        assert!(
            words.iter().any(|one| one.as_str() == said),
            "{said}: {words:?}"
        );
    }
}
