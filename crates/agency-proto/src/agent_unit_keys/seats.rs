//! The seats in a delegation's reach: a seat is in the reach by its place. A version of an agent's key may add, rename
//! and remove them, with the label rule of the agents and relays only among the members of the subtree; the seats it
//! removes are counted for the limits.
use super::labels::is_label_ok;
use super::Verdict;
use crate::ids::Id;
use crate::org::OrgDefinition;
use crate::seat::Seat;
use std::collections::HashSet;

fn is_in(places: &HashSet<Id>, seat: &Seat) -> bool {
    seat.unit.as_ref().is_some_and(|unit| places.contains(unit))
}

/// Checks the seats that `after` has in the places, and counts those `before` had there that `after` lacks.
pub(super) fn check_seats(
    before: &OrgDefinition,
    after: &OrgDefinition,
    places_before: &HashSet<Id>,
    places_after: &HashSet<Id>,
    verdict: &mut Verdict,
) -> Result<(), String> {
    let is_member_of_subtree = |relay: &Id| {
        after.people.iter().any(|person| {
            &person.id == relay
                && person
                    .unit
                    .as_ref()
                    .is_some_and(|unit| places_after.contains(unit))
        })
    };
    for seat in after.seats.iter().filter(|one| is_in(places_after, one)) {
        let old = before.seats.iter().find(|one| one.id == seat.id);
        if old.is_none_or(|one| one.label != seat.label)
            && !is_label_ok(after, &seat.id, &seat.label)
        {
            return Err(format!(
                "the label of seat {} is not one an agent's key may write",
                seat.id
            ));
        }
        let relays_changed = old.is_none_or(|one| one.relays != seat.relays);
        if relays_changed && !seat.relays.iter().all(is_member_of_subtree) {
            return Err(format!(
                "seat {} is relayed by someone who is not a member of the unit",
                seat.id
            ));
        }
    }
    verdict.removals += before
        .seats
        .iter()
        .filter(|one| is_in(places_before, one))
        .filter(|one| !after.seats.iter().any(|now| now.id == one.id))
        .count();
    Ok(())
}
