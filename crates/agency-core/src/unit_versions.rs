//! The root's node marks a version that a unit's key signed (agency#684), so that the org's chain keeps one writer per
//! version number: it checks the version as every node will, marks it with the org's sequencer key, and sends it out
//! as it sends its own. The mark never asks for presence and never touches the root key.
use crate::capabilities::check_before_signing;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{
    hold_versions, is_root, load, publish, refuse_new_hidden_labels, refuse_new_reserved_ids,
};
use crate::ports::UnitMark;
use crate::unseen;
use agency_proto::org::{verify_successor, SignedOrg};
use agency_proto::signed::Sequence;
use agency_proto::unit_keys::{check_unmarked, sequence_text};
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
/// The most requests a delegation's key makes of this route in an hour, taken or not: enough to sign again after a
/// version the root moved, few enough that a key, even a stolen one, cannot keep the root's node busy.
pub const REQUESTS_PER_HOUR: usize = 120;

/// Marks `doc`, a version of `org` that a unit's key signed, and keeps and sends it. Refused without a word of the org
/// (404) unless the signature is the delegation's; refused with the reason for a stale, suspended, oversized or
/// too-frequent version; 503 while a command holds the org's versions; 409 when the version is not the next one; and
/// with the rule's words when it changes what that key may not.
///
/// The mark is made last, once every check has passed, so no version this node refuses is ever marked.
pub fn mark(node: &Node, org: &Id, doc: SignedOrg) -> Result<SignedOrg> {
    check_signed(node, org, &doc)?;
    check_sequencer_key(node, org)?;
    let _versions = hold_versions(node, org)?;
    let current = load(node, org)?;
    check_next(org, &current, &doc)?;
    let unit = check_unmarked(&current, &doc).map_err(Error::bad_request)?;
    // Under the lock, so that two requests at once cannot both pass the last mark a rate allows.
    check_rates(node, org, &unit)?;
    doc.body.validate().map_err(Error::bad_request)?;
    refuse_new_hidden_labels(node, &doc.body)?;
    refuse_new_reserved_ids(node, &doc.body)?;
    // A unit's key changes no team's node and no field outside `unitShape`, so this refuses nothing today; it keeps a
    // field added later from reaching a node that does not list it.
    check_before_signing(node, &current.body, &doc.body)?;
    let marked = mark_with_sequencer(node, org, &current, doc)?;
    verify_successor(&current, &marked).map_err(Error::bad_request)?;
    // Indexed before it is kept and sent, under the lock: a crash between the two counts a mark that was not published
    // (which only spends some of the key's rate) rather than leaving one published uncounted.
    let kept = UnitMark::new(marked.body.version, unit, node.now_text());
    node.store().add_unit_mark(org, &kept, &day_ago(node))?;
    publish(node, &marked)?;
    Ok(marked)
}

/// Under the lock: `doc` is the next version. A root change held for the owner is no reason to wait: `sign_held`
/// applies it to the current version under the same lock, so it never conflicts with a marked one.
fn check_next(org: &Id, current: &SignedOrg, doc: &SignedOrg) -> Result<()> {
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
    Ok(())
}

/// Before the lock: that the key the org's current version names is here and can be read now. A key that cannot be
/// read without somebody answering a question (the keychain asks again after the program was updated) is found out
/// here, so that no mark holds the org's versions for it.
fn check_sequencer_key(node: &Node, org: &Id) -> Result<()> {
    let current = load(node, org)?;
    match sequencer_problem(node, &current) {
        Some(problem) => Err(Error::internal(problem)),
        None => Ok(()),
    }
}

/// What keeps this node from marking with the sequencer key `doc` names, in words that say what to do; `None` when
/// the key is not named, or is here and can be read. `agency status` says it too.
pub fn sequencer_problem(node: &Node, doc: &SignedOrg) -> Option<String> {
    let org = &doc.body.org;
    let key = doc.body.root.sequencer.as_ref()?;
    if !is_root(node, doc) {
        return None;
    }
    let keys = node.sequencer_keys();
    if !keys.holds(org, key) {
        return Some(format!(
            "this node keeps no sequencer key of org {org}{}",
            keys.absence_hint()
        ));
    }
    keys.check_readable(org, key)
        .err()
        .map(|why| format!("this node cannot read the sequencer key of org {org} now: {why}"))
}

fn mark_with_sequencer(
    node: &Node,
    org: &Id,
    current: &SignedOrg,
    doc: SignedOrg,
) -> Result<SignedOrg> {
    let sequencer = current
        .body
        .root
        .sequencer
        .clone()
        .filter(|key| node.sequencer_keys().holds(org, key))
        .ok_or_else(|| {
            Error::internal(format!(
                "this node keeps no sequencer key of org {org}{}",
                node.sequencer_keys().absence_hint()
            ))
        })?;
    let signature = node
        .sequencer_keys()
        .sign(org, &sequencer, &sequence_text(&doc))
        .map_err(Error::internal)?;
    Ok(SignedOrg {
        sequence: Some(Sequence { signature }),
        ..doc
    })
}

/// What is checked before the lock: that this node is the org's root and the version is signed by the key of a
/// delegation of the current version (anything else is refused as an unknown org is); then that the key is within its
/// requests, and the version fresh, not suspended and within the size.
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
    if !node.take_unit_request(org, unit, REQUESTS_PER_HOUR) {
        return Err(too_many(unit));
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
    Ok(())
}

fn day_ago(node: &Node) -> String {
    clock::format(node.now() - clock::Duration::days(1))
}

/// The rates, counted from this node's index of the marks it made (`UnitMark`), by when this node marked each: the
/// signer's own `at` counts for nothing here, and nothing is read but a small file.
fn check_rates(node: &Node, org: &Id, unit: &Id) -> Result<()> {
    let now = node.now();
    let (mut hour, mut day, mut org_day) = (0, 0, 0);
    for one in node.store().unit_marks(org) {
        let Some(age) = clock::parse(&one.at).map(|at| (now - at).whole_seconds()) else {
            continue;
        };
        if age > 24 * 60 * 60 {
            continue;
        }
        org_day += 1;
        if &one.unit == unit {
            day += 1;
            hour += usize::from(age <= 60 * 60);
        }
    }
    if hour >= MARKS_PER_HOUR || day >= MARKS_PER_DAY || org_day >= ORG_MARKS_PER_DAY {
        return Err(too_many(unit));
    }
    Ok(())
}

fn too_many(unit: &Id) -> Error {
    Error::new(
        ErrorKind::TooMany,
        format!(
            "the key of unit {unit} has signed as many versions as it may for now: try again later"
        ),
    )
}
