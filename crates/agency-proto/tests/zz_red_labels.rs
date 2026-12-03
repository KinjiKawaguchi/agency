//! #2038: the label rule ("a label that passes for someone", docs/protocol.md) is applied to an agent's label only.
//! A seat or an external party the agent's key adds may be labelled as a member or as `owner`, and is marked.
mod common;
use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::OrgDefinition;
use agency_proto::seat::{External, Seat};
use common::agent_unit_key_vectors::*;
use common::*;

fn verdict_of(edit: impl FnOnce(&mut OrgDefinition)) -> Result<bool, String> {
    let root = AccountKey::from_seed([1; 32]);
    let base = agent_delegated(&root, &genesis(&root));
    let mut after = OrgDefinition::successor_of(&base, AT.into());
    edit(&mut after);
    check_agent_change(&base.body, &after, &scout_delegation()).map(|v| v.arming.is_empty())
}

#[test]
fn a_seat_labelled_as_someone_is_not_marked() {
    for label in ["Owner", "Bob", "Security"] {
        let said = verdict_of(|b| {
            let seat = b.seat_in(Seat::new(id("chair"), label), Some(id("ops")));
            b.seats.push(seat);
        });
        println!("SEAT {label}: {said:?}");
        assert_ne!(said, Ok(true), "a seat labelled {label} is marked");
    }
}

#[test]
fn an_external_labelled_as_someone_is_not_marked() {
    for label in ["Owner", "Bob", "Security"] {
        let said = verdict_of(|b| {
            let mut one = b.externals[0].clone();
            one.id = id("counsel");
            one.label = label.into();
            one.relays = vec![];
            b.externals.push(External {
                added_by: Some(id("scout")),
                ..one
            });
        });
        println!("EXTERNAL {label}: {said:?}");
        assert_ne!(
            said,
            Ok(true),
            "an external party labelled {label} is marked"
        );
    }
}
