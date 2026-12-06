//! A claim link redeems the seat it was made for, so the links of a seat end whenever the seat leaves the definition,
//! however it leaves (removed, merged into a member, hosted, taken by a join, taken out by a unit's key), and when a
//! seat comes back under an id a link was made for. One function does it, and every version that is signed or marked
//! goes through it: `orgs::sign_by` for the root key's versions, `unit_versions::mark` for a unit key's. A use case
//! that changes seats does not end links itself, and so cannot forget to.
//!
//! The links end before the version is signed, so a link that cannot be ended stops the change; a change that then fails
//! to sign leaves a seat whose owner makes a new link.
use crate::claims::ClaimState;
use crate::error::Result;
use crate::node::Node;
use agency_proto::{Id, OrgDefinition, PublicKey};
use std::collections::BTreeSet;

/// Ends the claim links of every seat that is in `previous` and not in `next`, or the other way round. The claim that
/// the owner is confirming is the one exception: a seat hosted with the device key that claim redeemed with keeps that
/// claim, which `claims::confirm` marks as confirmed once the version is out.
pub(crate) fn end_for_changed_seats(
    node: &Node,
    previous: Option<&OrgDefinition>,
    next: &OrgDefinition,
) -> Result<()> {
    let Some(previous) = previous else {
        return Ok(());
    };
    let seats = |body: &OrgDefinition| -> BTreeSet<Id> {
        body.seats.iter().map(|one| one.id.clone()).collect()
    };
    let (before, after) = (seats(previous), seats(next));
    for seat in before.symmetric_difference(&after) {
        end_for_seat(node, &next.org, seat, &hosted_keys(next, seat))?;
    }
    Ok(())
}

/// The device keys of the member that has `seat`'s id in `body`: the keys the seat was hosted with.
fn hosted_keys(body: &OrgDefinition, seat: &Id) -> Vec<PublicKey> {
    body.people
        .iter()
        .filter(|person| &person.id == seat)
        .flat_map(|person| {
            person
                .devices
                .iter()
                .map(|device| device.public_key.clone())
        })
        .collect()
}

/// Ends every claim link made for `seat`, in whatever state it stands, except a claim a browser redeemed with one of
/// `hosted_with`. The links are found from the claims themselves, not from the index of links by seat, which names one
/// link and is written after it; the index keeps naming the claim that stays.
fn end_for_seat(node: &Node, org: &Id, seat: &Id, hosted_with: &[PublicKey]) -> Result<()> {
    let mut kept: Option<String> = None;
    for (digest, record) in node.store().claims() {
        if &record.org != org || &record.seat != seat {
            continue;
        }
        match &record.state {
            ClaimState::Redeemed(redemption) if hosted_with.contains(&redemption.public_key) => {
                kept = Some(digest);
            }
            _ => node.store().remove_claim(&digest)?,
        }
    }
    match kept {
        Some(digest) => node.store().save_claim_for_seat(org, seat, &digest),
        None => node.store().remove_claim_for_seat(org, seat),
    }
}
