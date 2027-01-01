//! A unit's own key (agency#684), on the node of the member the unit is delegated to: it makes the key, signs a change
//! below the unit with it (asking the owner as a root key does), has the root's node mark it, and keeps the marked
//! version. A root's node further on is caught up with and the change signed again, once; a key this node does not hold,
//! or one the root's node suspends, signs nothing that counts.
mod common;

use agency_core::reorganize::Reorganization;
use agency_core::{orgs, unit_changes, unit_delegations, units, ErrorKind};
use agency_proto::org::SignedOrg;
use agency_proto::org_units::OrgUnit;
use agency_proto::unit_keys::Delegation;
use agency_proto::{AccountKey, Id};
use common::{id, joined_bob, put_org_in_units, Running};
use serde_json::json;

fn acme() -> Id {
    id("acme")
}

fn current(running: &Running) -> SignedOrg {
    running.node.store().load_org(&acme()).unwrap().unwrap()
}

/// Gives bob's node every version of alice's org it lacks. The version in units is the test's own
/// (`put_org_in_units`), signed with alice's account key: bob's node is given it as it is, and takes the others.
async fn take_from(alice: &Running, bob: &Running) {
    let mut version = current(bob).body.version;
    while let Some(doc) = alice
        .node
        .store()
        .load_org_version(&acme(), version + 1)
        .unwrap()
    {
        if doc.body.is_in_units() && !current(bob).body.is_in_units() {
            bob.replace_kept_version(&doc);
        } else {
            orgs::receive(&bob.node, doc).await.unwrap();
        }
        version += 1;
    }
}

/// alice's org in units, with bob the head of `dev`, whose key bob's node made and the root delegated `dev` to.
async fn delegated() -> (Running, Running, Delegation) {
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
    take_from(&alice, &bob).await;
    let key = unit_changes::create_key(&bob.node, &acme(), &id("dev")).unwrap();
    let delegation = Delegation {
        unit: id("dev"),
        account: id("bob"),
        public_key: key,
        units: 4,
        agents: 4,
    };
    unit_delegations::set_delegation(&alice.node, &acme(), delegation.clone()).unwrap();
    take_from(&alice, &bob).await;
    (alice, bob, delegation)
}

fn add(unit: &str) -> Reorganization {
    serde_json::from_value(json!({ "units": [{ "id": unit, "label": "Web", "parent": "dev" }] }))
        .unwrap()
}

#[tokio::test]
async fn the_holders_node_signs_a_change_below_its_unit_and_keeps_it_marked() {
    let (alice, bob, _) = delegated().await;
    bob.root_keys.ask_presence(true);
    let marked = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap();
    assert_eq!(marked.unit, Some(id("dev")));
    assert!(marked.sequence.is_some(), "marked by the root's node");
    assert_eq!(current(&bob), marked, "kept on the holder's node");
    assert_eq!(current(&alice), marked, "and on the root's");
    assert_eq!(alice.sequencer_keys.signed(), 1);
    let prompts = bob.root_keys.prompts();
    assert_eq!(prompts.len(), 1, "{prompts:?}");
    assert!(
        prompts[0].starts_with("with the key of unit dev, acme: ")
            && prompts[0].contains("add department web"),
        "the owner is told which change one press signs: {prompts:?}"
    );
}

#[tokio::test]
async fn a_root_further_on_is_caught_up_with_and_the_change_signed_again() {
    let (alice, bob, _) = delegated().await;
    let ops = OrgUnit::new(id("ops"), "Ops").with_parent(Some(id("top")));
    units::add(&alice.node, &acme(), ops).unwrap();
    bob.root_keys.ask_presence(true);
    let marked = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap();
    assert_eq!(current(&alice), marked);
    assert!(
        marked.body.units().any(|one| one.id == id("ops")),
        "on the root's newest version"
    );
    assert_eq!(alice.sequencer_keys.signed(), 1);
    let prompts = bob.root_keys.prompts();
    assert_eq!(
        prompts.len(),
        2,
        "asked again for the change signed again: {prompts:?}"
    );
    assert!(
        prompts.iter().all(|one| one.contains("add department web")),
        "{prompts:?}"
    );
}

#[tokio::test]
async fn a_key_this_node_does_not_hold_signs_nothing() {
    let (alice, bob, delegation) = delegated().await;
    let elsewhere = Delegation {
        public_key: AccountKey::from_seed([0x61; 32]).public(),
        ..delegation
    };
    unit_delegations::set_delegation(&alice.node, &acme(), elsewhere).unwrap();
    take_from(&alice, &bob).await;
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "{refused}");
    assert_eq!(alice.sequencer_keys.signed(), 0);
}

#[tokio::test]
async fn the_roots_refusal_comes_back_in_its_words_and_nothing_is_kept() {
    let (alice, bob, _) = delegated().await;
    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), true).unwrap();
    let before = current(&bob);
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "{refused}");
    assert!(refused.to_string().contains("suspended"), "{refused}");
    assert_eq!(current(&bob), before);

    let outside: Reorganization = serde_json::from_value(
        json!({ "units": [{ "id": "ops", "label": "Ops", "parent": "top" }] }),
    )
    .unwrap();
    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), false).unwrap();
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &outside)
        .await
        .unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::BadRequest,
        "outside the subtree: {refused}"
    );
    assert_eq!(current(&bob), before);
}

#[tokio::test]
async fn a_key_is_made_only_for_a_unit_of_an_org_in_units() {
    let (alice, bob, _) = delegated().await;
    let _ = alice;
    let refused = unit_changes::create_key(&bob.node, &acme(), &id("nowhere")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused}");
}

#[tokio::test]
async fn a_delegation_to_another_account_is_not_signed_here_even_with_its_key() {
    let (alice, bob, delegation) = delegated().await;
    let to_alice = Delegation {
        account: id("alice"),
        ..delegation
    };
    unit_delegations::set_delegation(&alice.node, &acme(), to_alice).unwrap();
    take_from(&alice, &bob).await;
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "{refused}");
    assert!(refused.to_string().contains("alice's"), "{refused}");
}

#[tokio::test]
async fn a_removal_is_always_named_in_the_prompt() {
    let (_alice, bob, _) = delegated().await;
    unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap();
    let many: Reorganization = serde_json::from_value(json!({
        "units": [
            { "id": "u1", "label": "U1", "parent": "dev" },
            { "id": "u2", "label": "U2", "parent": "dev" },
            { "id": "u3", "label": "U3", "parent": "dev" },
        ],
        "remove": { "units": ["web"], "agents": [] },
    }))
    .unwrap();
    bob.root_keys.ask_presence(true);
    unit_changes::apply(&bob.node, &acme(), &id("dev"), &many)
        .await
        .unwrap();
    let prompts = bob.root_keys.prompts();
    assert!(
        prompts
            .iter()
            .any(|one| one.contains("remove department web")),
        "{prompts:?}"
    );
}

#[tokio::test]
async fn a_root_that_answers_409_twice_is_given_up_on_after_one_signature_again() {
    let (alice, bob, _) = delegated().await;
    // bob's copy of the newest version differs from alice's: every version bob signs follows a version alice does
    // not have, and alice has nothing newer to give.
    let mut diverged = current(&bob);
    diverged.body.label = "Acme as bob has it".into();
    bob.replace_kept_version(&diverged);
    let signed_before = bob.root_keys.signed();
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused}");
    assert!(
        refused.to_string().contains("sign the change again"),
        "the root's words: {refused}"
    );
    assert_eq!(
        bob.root_keys.signed() - signed_before,
        2,
        "signed, and signed again once"
    );
    assert_eq!(alice.sequencer_keys.signed(), 0);
}

#[tokio::test]
async fn a_root_that_does_not_take_the_version_is_said_in_words_that_cover_an_older_release() {
    let (alice, bob, _) = delegated().await;
    unit_delegations::remove_delegation(&alice.node, &acme(), &id("dev")).unwrap();
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused}");
    let said = refused.to_string();
    assert!(
        said.contains("holds no delegation this key signs for"),
        "{said}"
    );
    assert!(
        said.contains("its release marks no version a unit's key signs (update it)"),
        "{said}"
    );
}

#[tokio::test]
async fn a_root_that_gives_no_answer_is_named() {
    let (mut alice, bob, _) = delegated().await;
    let root_node = alice.url();
    alice.stop().await;
    let failed = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(failed.kind, ErrorKind::Unavailable, "{failed}");
    let said = failed.to_string();
    assert!(said.contains(&format!("{root_node}: ")), "{said}");
}

/// alice's own org in units, alice the head of `dev` and the holder of its key: her node holds the org's root key and
/// has no entry for a root's node, as no node has for an org it is the root of.
async fn root_holds_its_own_unit() -> Running {
    let (alice, _) = common::alice().await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "alice" },
            { "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } },
        ]),
        json!([]),
        &[("alice", "dev")],
        "top",
    );
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let key = unit_changes::create_key(&alice.node, &acme(), &id("dev")).unwrap();
    let delegation = Delegation {
        unit: id("dev"),
        account: id("alice"),
        public_key: key,
        units: 4,
        agents: 4,
    };
    unit_delegations::set_delegation(&alice.node, &acme(), delegation).unwrap();
    assert_eq!(
        alice.node.config().root_node(&acme()),
        None,
        "no entry for a root's node"
    );
    alice
}

#[tokio::test]
async fn a_node_that_holds_the_root_applies_a_change_below_its_unit_and_marks_it_itself() {
    let alice = root_holds_its_own_unit().await;
    let before = current(&alice).body.version;
    let marked = unit_changes::apply(&alice.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap();
    assert_eq!(marked.unit, Some(id("dev")));
    assert!(marked.sequence.is_some(), "marked by this node, the root's");
    assert_eq!(marked.body.version, before + 1);
    assert_eq!(current(&alice), marked, "kept");
    assert_eq!(alice.sequencer_keys.signed(), 1);
}

#[tokio::test]
async fn a_node_that_holds_the_root_judges_the_change_as_the_roots_route_does() {
    let alice = root_holds_its_own_unit().await;
    let outside: Reorganization = serde_json::from_value(
        json!({ "units": [{ "id": "ops", "label": "Ops", "parent": "top" }] }),
    )
    .unwrap();
    let before = current(&alice);
    let refused = unit_changes::apply(&alice.node, &acme(), &id("dev"), &outside)
        .await
        .unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::BadRequest,
        "outside the unit: {refused}"
    );
    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), true).unwrap();
    let refused = unit_changes::apply(&alice.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "{refused}");
    assert!(refused.to_string().contains("suspended"), "{refused}");
    assert_eq!(current(&alice), before, "nothing was kept");
    assert_eq!(alice.sequencer_keys.signed(), 0);
}

#[tokio::test]
async fn a_node_that_does_not_hold_the_root_and_has_no_entry_for_it_is_refused_as_before() {
    let (_, bob, _) = delegated().await;
    bob.node
        .update_config(|config| {
            config
                .trusted
                .iter_mut()
                .for_each(|one| one.root_node = None)
        })
        .unwrap();
    assert_eq!(bob.node.config().root_node(&acme()), None);
    let before = current(&bob);
    let refused = unit_changes::apply(&bob.node, &acme(), &id("dev"), &add("web"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Unavailable, "{refused}");
    assert!(
        refused
            .to_string()
            .contains("this node does not know where the root of org acme runs"),
        "{refused}"
    );
    assert_eq!(current(&bob), before);
}
