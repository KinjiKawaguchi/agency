//! The root's node marks a version that a unit's key signed (agency#684), so that the org's chain keeps one writer per
//! version number: it checks the version as every node will, marks it with the org's sequencer key, and sends it out
//! as it sends its own. The mark never asks for presence and never touches the root key.
use crate::capabilities::{check_before_signing, check_before_signing_with};
use crate::change_words::every_change_leading_first;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{
    hold_versions, is_root, load, publish, refuse_new_hidden_labels, refuse_new_local_origins,
    refuse_new_reserved_ids,
};
use crate::pending_root::{hold, RootChange};
use crate::ports::UnitMark;
use crate::unit_delegations::suspended_by;
use crate::unseen;
use agency_proto::about::Capability;
use agency_proto::agent_unit_keys::{check_agent_change, delegation_of, verdict, AgentDelegation};
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg};
use agency_proto::root_change::RootAnswer;
use agency_proto::signed::Sequence;
use agency_proto::unit_keys::{check_unmarked, sequence_text};
use agency_proto::{clock, Id};
use std::collections::BTreeSet;

/// How far a unit-signed version's `at` may be from this node's clock, either way: a change signed and then left is
/// not marked later.
pub const MARK_FRESH_SECONDS: i64 = 5 * 60;
/// The most bytes a version this node marks has as it travels.
pub const MAX_MARKED_BYTES: usize = 512 * 1024;
/// The most requests a delegation's key makes of this route in an hour, taken or not: enough to sign again after a
/// version the root moved, few enough that a key, even a stolen one, cannot keep the root's node busy.
pub const REQUESTS_PER_HOUR: usize = 120;

/// Marks `doc`, a version of `org` that a unit's key signed, and keeps and sends it; a version of an agent's key that
/// arms, or removes more than its delegation allows, is held for the owner instead (202). Refused without a word of the
/// org (404) unless the signature is the delegation's; refused with the reason for a stale, suspended, oversized or
/// too-frequent version; 503 while a command holds the org's versions; 409 when the version is not the next one; and
/// with the rule's words when it changes what that key may not.
///
/// The mark is made last, once every check has passed, so no version this node refuses is ever marked.
pub fn mark(node: &Node, org: &Id, doc: SignedOrg) -> Result<RootAnswer> {
    check_signed(node, org, &doc)?;
    check_sequencer_key(node, org)?;
    let _versions = hold_versions(node, org)?;
    let current = load(node, org)?;
    check_next(org, &current, &doc)?;
    let judged = judge(node, org, &current, &doc)?;
    // Under the lock, so that two requests at once cannot both pass the last mark a rate allows. A version held for the
    // owner is no mark, so no rate counts it.
    if judged.changes.is_none() {
        check_rates(
            node,
            org,
            &judged.unit,
            rate_limits(&current.body, &judged.unit),
        )?;
    }
    doc.body.validate().map_err(Error::bad_request)?;
    refuse_new_hidden_labels(node, &doc.body)?;
    refuse_new_reserved_ids(node, &doc.body)?;
    let is_agent = delegation_of(&current.body, &judged.unit).is_some();
    refuse_new_local_origins(node, Some(&current.body), &doc.body, is_agent)?;
    // A unit's key changes no team's node and no field outside `unitShape`, so this refuses nothing today; it keeps a
    // field added later from reaching a node that does not list it.
    check_before_signing(node, &current.body, &doc.body)?;
    if let Some(changes) = judged.changes {
        return hold(
            node,
            org,
            RootChange::Unit {
                held: Box::new(doc),
                changes,
            },
        );
    }
    // A node without `agentUnitWholeSubtree` refuses a holder's version that takes what it removes out of a
    // delegation's list, so the mark waits until every node of the org lists it. A held version is the root's to sign.
    if shortens_a_list(&current.body, &doc.body) {
        let rule = BTreeSet::from([Capability::AgentUnitWholeSubtree]);
        check_before_signing_with(node, &current.body, &doc.body, &rule)?;
    }
    // A unit's key can take a seat out of its unit: the links of the seats it changes end before the mark is made.
    crate::seat_links::end_for_changed_seats(node, Some(&current.body), &doc.body)?;
    let marked = mark_with_sequencer(node, org, &current, doc)?;
    verify_successor(&current, &marked).map_err(Error::bad_request)?;
    // Indexed before it is kept and sent, under the lock: a crash between the two counts a mark that was not published
    // (which only spends some of the key's rate) rather than leaving one published uncounted.
    let kept = UnitMark::new(marked.body.version, judged.unit, node.now_text())
        .with_removals(u32::try_from(judged.removals).unwrap_or(u32::MAX));
    node.store().add_unit_mark(org, &kept, &day_ago(node))?;
    publish(node, &marked)?;
    Ok(RootAnswer::Signed(Box::new(marked)))
}

/// Whether a delegation of `next` lists other ids than the same unit's delegation in `current`: in a version of a
/// holder's key the check lets that be only what the version removes.
fn shortens_a_list(current: &OrgDefinition, next: &OrgDefinition) -> bool {
    next.root.agent_delegations.iter().any(|now| {
        delegation_of(current, &now.unit).is_some_and(|was| {
            (&was.units, &was.agents, &was.externals) != (&now.units, &now.agents, &now.externals)
        })
    })
}

/// What the check made of a version: its unit, how many things it removes, and, when the owner must sign it, what it
/// does in words (written here from the difference, never from the holder's words).
struct Judged {
    unit: Id,
    removals: usize,
    changes: Option<Vec<String>>,
}

/// Under the lock: that `doc` changes only what its key may, as every node will check it. A version of an agent's key
/// that arms, or whose removals pass its delegation's limits for the version or for the hour, is for the owner to sign.
fn judge(node: &Node, org: &Id, current: &SignedOrg, doc: &SignedOrg) -> Result<Judged> {
    let delegation = doc
        .unit
        .as_ref()
        .and_then(|unit| delegation_of(&current.body, unit));
    let Some(delegation) = delegation else {
        let unit = check_unmarked(current, doc).map_err(Error::bad_request)?;
        return Ok(Judged {
            unit,
            removals: 0,
            changes: None,
        });
    };
    let (unit, change) = verdict(current, doc).map_err(Error::bad_request)?;
    let removals = change.removals;
    let is_for_the_owner =
        needs_owner_signature(delegation, !change.arming.is_empty(), removals, || {
            removed_this_hour(node, org, &unit)
        })?;
    Ok(Judged {
        unit,
        removals,
        changes: is_for_the_owner.then(|| {
            every_change_leading_first(&current.body, &doc.body)
                .into_iter()
                .map(|(words, _)| words)
                .collect()
        }),
    })
}

/// Only exceeding the per-version limit skips the fallible count, even when the version arms
/// or the delegation has no hourly limit.
pub(crate) fn needs_owner_signature(
    delegation: &AgentDelegation,
    arms: bool,
    removals: usize,
    removed_this_hour: impl FnOnce() -> Result<usize>,
) -> Result<bool> {
    let is_past = |limit: Option<u32>, count: usize| limit.is_some_and(|one| count > one as usize);
    let is_over_the_limits = is_past(delegation.removals_per_version, removals)
        || is_past(
            delegation.removals_per_hour,
            removed_this_hour()? + removals,
        );
    Ok(arms || is_over_the_limits)
}

/// How many things the marks this node made for `unit` in the last hour removed.
fn removed_this_hour(node: &Node, org: &Id, unit: &Id) -> Result<usize> {
    let now = node.now();
    Ok(removed(&node.store().unit_marks(org)?, now, unit))
}

pub(crate) fn removed(marks: &[UnitMark], now: clock::OffsetDateTime, unit: &Id) -> usize {
    marks
        .iter()
        .filter(|one| &one.unit == unit)
        .filter(|one| clock::parse(&one.at).is_some_and(|at| (now - at).whole_seconds() <= 60 * 60))
        .map(|one| one.removals as usize)
        .sum()
}

/// The body the owner's root key signs for a held version of an agent's key: the holder's, as it was signed, while it is
/// still the next version after the newest one and the delegation, the key and the rules it was checked against are still
/// there. Anything else is dropped, and the holder signs again.
pub(crate) fn held_body(
    node: &Node,
    current: &SignedOrg,
    held: &SignedOrg,
) -> Result<OrgDefinition> {
    // `prev` names the digest of the version it follows, which fixes its number: it was checked as the next one when held.
    if held.body.prev.as_deref() != Some(current.digest().as_str()) {
        return Err(Error::new(
            ErrorKind::Conflict,
            "the org moved on after the holder signed this: it signs the change again",
        ));
    }
    let unit = held
        .unit
        .as_ref()
        .ok_or_else(|| Error::bad_request("a held version of a unit's key names no unit"))?;
    let delegation = delegation_of(&current.body, unit).ok_or_else(|| {
        Error::new(
            ErrorKind::Conflict,
            format!("unit {unit} is no longer delegated to an agent"),
        )
    })?;
    if let Some(suspended) = suspended_by(node, &current.body, unit)? {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the key of unit {suspended} is suspended on this node"),
        ));
    }
    check_agent_change(&current.body, &held.body, delegation).map_err(Error::bad_request)?;
    held.body.validate().map_err(Error::bad_request)?;
    refuse_new_hidden_labels(node, &held.body)?;
    refuse_new_reserved_ids(node, &held.body)?;
    refuse_new_local_origins(node, Some(&current.body), &held.body, true)?;
    check_before_signing(node, &current.body, &held.body)?;
    Ok(held.body.clone())
}

/// How many versions of `unit`'s key this node marks in an hour and in a day: the limits an agent's delegation sets,
/// each one left out being none. A person's key has none: a delegation carries no limit on counts unless the one who
/// delegates sets it (the owner, 12/11).
pub(crate) fn rate_limits(current: &OrgDefinition, unit: &Id) -> Rates {
    delegation_of(current, unit).map_or((None, None), |one| {
        (
            one.per_hour.map(|limit| limit as usize),
            one.per_day.map(|limit| limit as usize),
        )
    })
}

/// A key's limits of versions an hour and a day, `None` being no limit.
type Rates = (Option<usize>, Option<usize>);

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
    let is_signed = doc.body.org == *org
        && doc.sequence.is_none()
        && is_signed_by_delegation(&current.body, unit, doc);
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
    if let Some(suspended) = suspended_by(node, &current.body, unit)? {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("the key of unit {suspended} is suspended on the root's node"),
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

/// Whether `doc` is signed by the key the current version delegates `unit` to: a person's, or an agent's.
fn is_signed_by_delegation(current: &OrgDefinition, unit: &Id, doc: &SignedOrg) -> bool {
    if let Some(delegation) = current
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)
    {
        return doc.signer == delegation.account && doc.verify_unit(&delegation.public_key);
    }
    delegation_of(current, unit)
        .is_some_and(|one| doc.signer == one.agent && doc.verify_agent_unit(&one.public_key))
}

fn day_ago(node: &Node) -> String {
    clock::format(node.now() - clock::Duration::days(1))
}

/// The rates, counted from this node's index of the marks it made (`UnitMark`), by when this node marked each: the
/// signer's own `at` counts for nothing here, and nothing is read but a small file. A limit left out is never reached.
fn check_rates(node: &Node, org: &Id, unit: &Id, limits: Rates) -> Result<()> {
    let now = node.now();
    check_mark_count(&node.store().unit_marks(org)?, now, unit, limits)
}

pub(crate) fn check_mark_count(
    marks: &[UnitMark],
    now: clock::OffsetDateTime,
    unit: &Id,
    (per_hour, per_day): Rates,
) -> Result<()> {
    let (mut hour, mut day) = (0, 0);
    for one in marks {
        let Some(age) = clock::parse(&one.at).map(|at| (now - at).whole_seconds()) else {
            continue;
        };
        if &one.unit != unit || age > 24 * 60 * 60 {
            continue;
        }
        day += 1;
        hour += usize::from(age <= 60 * 60);
    }
    let is_at = |limit: Option<usize>, count: usize| limit.is_some_and(|one| count >= one);
    if is_at(per_hour, hour) || is_at(per_day, day) {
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
