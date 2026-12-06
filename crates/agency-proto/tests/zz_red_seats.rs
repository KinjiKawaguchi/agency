//! #2038: a seat in the delegation's reach that a version of the agent's key removes is not counted in `removals`,
//! though docs/protocol.md ("Held for the owner") names seats among the things counted for the limits.
mod common;

use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::OrgDefinition;
use agency_proto::seat::Seat;
use common::agent_unit_key_vectors::*;
use common::*;

fn with_seats(count: usize) -> OrgDefinition {
    let root = AccountKey::from_seed([1; 32]);
    let base = agent_delegated(&root, &genesis(&root));
    let mut body = OrgDefinition::successor_of(&base, AT.into());
    for n in 0..count {
        let seat = Seat::new(id(&format!("chair{n}")), format!("Chair {n}"));
        let seat = body.seat_in(seat, Some(id("ops")));
        body.seats.push(seat);
    }
    body
}

#[test]
fn removing_seats_in_reach_is_counted() {
    let before = with_seats(5);
    let mut after = before.clone();
    after
        .seats
        .retain(|seat| !seat.id.as_str().starts_with("chair"));
    let verdict = check_agent_change(&before, &after, &scout_delegation())
        .expect("removing seats in reach is within reach");
    assert_eq!(
        verdict.removals, 5,
        "five seats removed, {} counted",
        verdict.removals
    );
}
