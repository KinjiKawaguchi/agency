//! The root's node marks a version that a unit's key signed (agency#684), so that the org's chain keeps one writer per
//! version number: it checks the version as every node will, marks it with the org's sequencer key, and sends it out
//! as it sends its own. The mark never asks for presence and never touches the root key.
use crate::capabilities::check_before_signing;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{
    hold_versions, is_root, load, publish, refuse_new_hidden_labels, refuse_new_reserved_ids,
};
use crate::unseen;
use agency_proto::org::{verify_successor, SignedOrg};
use agency_proto::signed::Sequence;
use agency_proto::unit_keys::sequence_text;
use agency_proto::{clock, Id};

/// How far a unit-signed version's `at` may be from this node's clock, either way: a change signed and then left is
/// not marked later.
pub const MARK_FRESH_SECONDS: i64 = 5 * 60;
/// The most bytes a version this node marks has as it travels.
pub const MAX_MARKED_BYTES: usize = 512 * 1024;
/// The most versions of one delegation this node marks in an hour, and in a day; and of all of an org's delegations
/// in a day.
pub const MARKS_PER_HOUR: usize = 30;
pub const MARKS_PER_DAY: usize = 200;
pub const ORG_MARKS_PER_DAY: usize = 600;

/// Marks `doc`, a version of `org` that a unit's key signed, and keeps and sends it. Refused without a word of the org
/// (404) unless the signature is the delegation's; refused with the reason for a stale, suspended, oversized or
/// too-frequent version; 503 while a command holds the org's versions; and with the rule's words when the version
/// changes what that key may not.
pub fn mark(node: &Node, org: &Id, doc: SignedOrg) -> Result<SignedOrg> {
    check_signed(node, org, &doc)?;
    let _versions = hold_versions(node, org)?;
    let current = load(node, org)?;
    if doc.body.version != current.body.version + 1
        || doc.body.prev.as_deref() != Some(current.digest().as_str())
    {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "org {org} is at version {}: read it and sign the change again on it",
                current.body.version
            ),
        ));
    }
    let sequencer = current
        .body
        .root
        .sequencer
        .clone()
        .filter(|key| node.sequencer_keys().holds(org, key))
        .ok_or_else(|| Error::internal(format!("this node keeps no sequencer key of org {org}")))?;
    let signature = node
        .sequencer_keys()
        .sign(org, &sequencer, &sequence_text(&doc))
        .map_err(Error::internal)?;
    let marked = SignedOrg {
        sequence: Some(Sequence { signature }),
        ..doc
    };
    verify_successor(&current, &marked).map_err(Error::bad_request)?;
    refuse_new_hidden_labels(node, &marked.body)?;
    refuse_new_reserved_ids(node, &marked.body)?;
    check_before_signing(node, &current.body, &marked.body)?;
    publish(node, &marked)?;
    Ok(marked)
}

/// What is checked before the lock: that this node is the org's root and the version is signed by the key of a
/// delegation of the current version (anything else is refused as an unknown org is), and that it is fresh, not
/// suspended, within the size and within the rates.
fn check_signed(node: &Node, org: &Id, doc: &SignedOrg) -> Result<()> {
    let refused =
        || unseen::refused("a version for a unit's key that no delegation of this org signed");
    let current = load(node, org).map_err(|_| refused())?;
    let unit = doc.unit.as_ref().ok_or_else(refused)?;
    let delegation = current
        .body
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)
        .ok_or_else(refused)?;
    let is_signed = doc.body.org == *org
        && doc.sequence.is_none()
        && doc.signer == delegation.account
        && doc.verify_unit(&delegation.public_key);
    if !is_signed || !is_root(node, &current) {
        return Err(refused());
    }
    let is_fresh = clock::parse(&doc.body.at)
        .is_some_and(|at| (node.now() - at).whole_seconds().abs() <= MARK_FRESH_SECONDS);
    if !is_fresh {
        return Err(Error::bad_request(format!(
            "the version was signed more than {MARK_FRESH_SECONDS} seconds from this node's time: sign it again"
        )));
    }
    if node.store().suspended_unit_keys(org).contains(unit) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("the key of unit {unit} is suspended on the root's node"),
        ));
    }
    // Measured on the canonical JSON, a few percent under the bytes that travel (which carry nulls too), far under the
    // 1.5 MiB the root's node signs at most.
    let size = agency_proto::canonical::canonical_of(doc).map_or(usize::MAX, |text| text.len());
    if size > MAX_MARKED_BYTES {
        return Err(Error::bad_request(format!(
            "a version a unit's key signs is at most {MAX_MARKED_BYTES} bytes"
        )));
    }
    check_rates(node, org, unit)
}

/// The rates, counted from the versions this node keeps: a restart forgets nothing and nothing new is stored. A
/// version's age is read from its own `at`, which its signer chose; since a version is marked only within
/// `MARK_FRESH_SECONDS` of this node's time, a signer who moves `at` gains at most that much of each window.
fn check_rates(node: &Node, org: &Id, unit: &Id) -> Result<()> {
    let now = node.now();
    let (mut hour, mut day, mut org_day) = (0, 0, 0);
    let mut version = load(node, org)?.body.version;
    while version > 0 {
        let Some(doc) = node.store().load_org_version(org, version) else {
            break;
        };
        let age = clock::parse(&doc.body.at).map_or(i64::MAX, |at| (now - at).whole_seconds());
        if age > 24 * 60 * 60 {
            break;
        }
        if doc.sequence.is_some() {
            org_day += 1;
            if doc.unit.as_ref() == Some(unit) {
                day += 1;
                hour += usize::from(age <= 60 * 60);
            }
        }
        version -= 1;
    }
    if hour >= MARKS_PER_HOUR || day >= MARKS_PER_DAY || org_day >= ORG_MARKS_PER_DAY {
        return Err(Error::new(
            ErrorKind::TooMany,
            format!("the key of unit {unit} has signed as many versions as it may for now: try again later"),
        ));
    }
    Ok(())
}
