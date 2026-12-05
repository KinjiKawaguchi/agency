//! The seats in a delegation's reach: a seat is in the reach by its place. A version of an agent's key may add, rename
//! and remove them, with the label rule of the agents and relays only among the members of the subtree; the seats it
//! removes are counted for the limits.
use super::change::is_member_of;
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
    let is_member_of_subtree = |relay: &Id| is_member_of(after, places_after, relay);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::AccountKey;
    use crate::org::Root;

    fn id(text: &str) -> Id {
        Id::try_from(text.to_owned()).unwrap()
    }

    fn seat(name: &str, label: &str, unit: &str) -> Seat {
        let mut seat = Seat::new(id(name), label);
        seat.unit = Some(id(unit));
        seat
    }

    fn definition(seats: Vec<Seat>) -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let mut definition = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        );
        definition.seats = seats;
        definition
    }

    fn removals(before: &OrgDefinition, after: &OrgDefinition) -> Result<usize, String> {
        let places: HashSet<Id> = HashSet::from([id("ops")]);
        let mut verdict = Verdict::default();
        check_seats(before, after, &places, &places, &mut verdict)?;
        Ok(verdict.removals)
    }

    /// A seat is in the reach by its place: the seats of other places are the business of the comparison of everything
    /// outside the reach, and are neither checked nor counted here.
    #[test]
    fn only_the_seats_in_the_places_are_checked_and_counted() {
        let chair = seat("chair", "Chair", "ops");
        let stool = seat("stool", "Stool", "dev");
        let before = definition(vec![chair.clone(), stool.clone()]);
        assert_eq!(removals(&before, &before), Ok(0));
        assert_eq!(
            removals(&before, &definition(vec![stool.clone()])),
            Ok(1),
            "a seat in the places is taken out"
        );
        assert_eq!(
            removals(&before, &definition(vec![chair.clone()])),
            Ok(0),
            "a seat in another place is not this key's to count"
        );
        let outside_with_a_reserved_label = seat("lounge", "Owner", "dev");
        let after = definition(vec![chair, stool, outside_with_a_reserved_label]);
        assert_eq!(
            removals(&before, &after),
            Ok(0),
            "the label rule is for the seats in the places"
        );
        let inside_with_a_reserved_label = definition(vec![seat("lounge", "Owner", "ops")]);
        assert!(removals(&before, &inside_with_a_reserved_label).is_err());
    }
}
