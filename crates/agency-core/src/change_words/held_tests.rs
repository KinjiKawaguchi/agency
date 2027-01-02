//! Property: what the owner is shown of a held version, what an approval of it would bind and what the history says of
//! the same difference are the same changes, one for one. Each line has its fields, none is left out, and no line is said
//! with the fields of another.
//! Bounds: the changes of `property_tests`, any number of them together, on one small org.
use super::complete_tests::{definition, read, set};
use super::property_tests::changes;
use super::{every_change_leading_first, every_change_with_fields};
use crate::pending_root::{PendingRootChange, RootChange};
use agency_proto::held_approval::{
    check_held_approval, held_change_digest, held_change_text, rank_needed, HeldApproval,
};
use agency_proto::history::HistoryChange;
use agency_proto::org::printable;
use agency_proto::root_change::RootChangeRef;
use agency_proto::{AccountKey, Id, Kind, OrgDefinition, Signed, Timestamp};
use proptest::prelude::*;
use proptest::sample::subsequence;
use serde_json::{json, Value};

/// The version after `definition()`, with each of `chosen` made.
fn next_with(chosen: &[(&str, &str, Value)]) -> Value {
    let mut next = definition();
    set(&mut next, "", "version", &json!(2));
    for (at, field, value) in chosen {
        set(&mut next, at, field, value);
    }
    next
}

/// The version `after` that scout signed with the key of `dev`, held with `sentences`.
fn held(after: &OrgDefinition, sentences: Vec<String>) -> PendingRootChange {
    let id = |raw: &str| Id::parse(raw).unwrap();
    let key = AccountKey::from_seed([6; 32]);
    let doc = Signed::sign_agent_unit(after.clone(), id("dev"), id("scout"), None, &key).unwrap();
    PendingRootChange {
        id: "h".repeat(43),
        org: id("acme"),
        received_at: "2026-12-21T00:00:00Z".into(),
        order: 1,
        change: RootChange::Unit {
            held: Box::new(doc),
            changes: sentences,
        },
        signed_version: None,
        signing: None,
        approvals: vec![],
    }
}

/// The sentences the node holds a version with, as `unit_versions` writes them when it comes.
fn sentences(before: &OrgDefinition, after: &OrgDefinition) -> Vec<String> {
    every_change_leading_first(before, after)
        .into_iter()
        .map(|(words, _)| words)
        .collect()
}

/// Each line of `shown` with its fields, in an order of its own, so that two lists of the same changes are equal.
fn in_order(shown: impl IntoIterator<Item = (String, HistoryChange)>) -> Vec<String> {
    let mut lines: Vec<String> = shown
        .into_iter()
        .map(|(words, fields)| format!("{} {}", printable(&words), json!(fields)))
        .collect();
    lines.sort();
    lines
}

/// The sentences that an approval of `shown` binds: those of the text its digest is made of.
fn bound(shown: &RootChangeRef) -> Value {
    let text: Value = serde_json::from_str(&held_change_text(shown).unwrap()).unwrap();
    assert!(text.get("changeDetails").is_none(), "{text}");
    text["changes"].clone()
}

proptest! {
    #[test]
    fn what_is_shown_what_is_bound_and_the_history_are_the_same_changes(
        chosen in subsequence(changes(), 1..=changes().len())
    ) {
        let before = read(&definition());
        let after = read(&next_with(&chosen));
        let lines = sentences(&before, &after);
        let shown = held(&after, lines.clone()).as_ref_in(&before);

        let details = shown.change_details.clone();
        prop_assert!(details.is_some(), "no fields for {:?}", shown.changes);
        let details = details.unwrap_or_default();
        prop_assert_eq!(details.len(), shown.changes.len());
        prop_assert_eq!(
            in_order(shown.changes.iter().cloned().zip(details)),
            in_order(every_change_with_fields(&before, &after)),
            "the history says the same"
        );
        prop_assert_eq!(bound(&shown), json!(shown.changes), "an approval would bind every line");
        prop_assert_eq!(rank_needed(&before, &shown), None, "and none is taken");

        // A line dropped from what is held is another change for an approval, and has no fields to hide it behind.
        for dropped in 0..lines.len() {
            let mut fewer = lines.clone();
            fewer.remove(dropped);
            let fewer = held(&after, fewer).as_ref_in(&before);
            prop_assert_ne!(held_change_digest(&fewer), held_change_digest(&shown));
            prop_assert_eq!(fewer.change_details, None);
        }
    }

    /// Once the org has moved on, the sentences are still those the version came with, and no field is said of them,
    /// whatever moved.
    #[test]
    fn over_another_version_the_sentences_stand_alone(
        chosen in subsequence(changes(), 1..=changes().len()),
        moved_by in subsequence(changes(), 0..=changes().len())
    ) {
        let before = read(&definition());
        let after = read(&next_with(&chosen));
        let held = held(&after, sentences(&before, &after));
        let shown = held.as_ref_in(&read(&next_with(&moved_by)));
        prop_assert_eq!(&shown.changes, &held.as_ref_in(&before).changes);
        prop_assert_eq!(shown.change_details, None);
    }
}

/// A node that reads no version of the org says the sentences, and no fields of them.
#[test]
fn a_held_version_has_fields_only_over_a_version_of_its_org() {
    let before = read(&definition());
    let after = read(&next_with(&[("/units/1", "label", json!("Quality"))]));
    let held = held(&after, sentences(&before, &after));
    assert_eq!(held.as_ref_for_desk().change_details, None);
    assert_eq!(
        held.as_ref_in(&before).change_details.map(|all| all.len()),
        Some(1)
    );
}

/// A version that was held by a release that had one sentence for all that changed of an entry: the owner sees the
/// sentences it was held with, and the digest of the change is made of them, as it was. No field is said of them, and the
/// sentences of this release are another change. No device's approval of this kind is taken (`rank_needed`): the owner
/// signs it with `agency root-sign`.
#[test]
fn a_change_held_with_older_sentences_keeps_them_and_its_digest() {
    let root = AccountKey::from_seed([1; 32]);
    let phone = AccountKey::from_seed([2; 32]);
    let device = json!({ "id": phone.public().device_id(), "label": "Phone", "publicKey": phone.public(),
        "addedAt": AT, "custody": "hardware" });
    let mut base = definition();
    set(&mut base, "/people/0", "devices", &json!([device]));
    let newest = Signed::sign(Kind::Org, read(&base), Id::parse("alice").unwrap(), &root).unwrap();
    let mut next = base.clone();
    set(&mut next, "", "version", &json!(2));
    set(&mut next, "/units/1", "label", &json!("Quality"));
    let after = read(&next);

    let older = vec!["change department qa".to_owned()];
    let held_before = held(&after, older.clone());
    let shown = held_before.as_ref_in(&newest.body);
    assert_eq!(shown.changes, older);
    assert_eq!(
        shown.change_details, None,
        "no value stands beside an older sentence"
    );

    let approval = |change: &RootChangeRef| HeldApproval {
        org: newest.body.org.clone(),
        root: root.public(),
        account: newest.body.root.account.clone(),
        device: phone.public().device_id(),
        handle: change.id.clone(),
        change: held_change_digest(change).unwrap(),
        after: newest.body.version,
        after_digest: newest.digest(),
        once: "00112233445566778899aabbccddeeff".into(),
        at: Timestamp::parse(AT).unwrap(),
        ends: Timestamp::parse("2026-12-17T12:10:00Z").unwrap(),
    };
    let check = |change: &RootChangeRef| {
        let signer = phone.public().device_id();
        let signed = Signed::sign(Kind::HeldApproval, approval(change), signer, &phone).unwrap();
        let now = agency_proto::clock::parse("2026-12-17T12:01:00Z").unwrap();
        check_held_approval(&newest, &held_before.as_ref_for_desk(), &signed, now).map(|_| ())
    };
    assert_eq!(rank_needed(&newest.body, &shown), None);
    assert_eq!(check(&shown), Ok(()), "the digest is of the sentences kept");
    let now_said = held(&after, sentences(&newest.body, &after)).as_ref_in(&newest.body);
    assert_eq!(
        now_said.changes,
        ["rename department qa from \"QA\" to \"Quality\""]
    );
    assert_eq!(
        check(&now_said),
        Err("the approval is for another change".into())
    );
}

const AT: &str = "2026-12-17T12:00:00Z";
