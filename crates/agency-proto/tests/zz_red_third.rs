//! #2038 at 503dc6af: what the seat fix does not cover. An external party's relays are not checked as a seat's are
//! (members of the unit only), and a unit's label is not under the label rule.
mod common;
use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::OrgDefinition;
use agency_proto::org_units::OrgUnit;
use agency_proto::seat::External;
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
fn an_external_the_key_adds_is_relayed_only_by_members_of_the_unit() {
    let said = verdict_of(|b| {
        let one = b.externals[0].clone();
        b.externals.push(External {
            id: id("counsel"),
            label: "Counsel".into(),
            relays: vec![id("bob")],
            added_by: Some(id("scout")),
            ..one
        });
    });
    println!("EXTERNAL ADDED, relayed by bob (outside the unit): {said:?}");
    assert_ne!(said, Ok(true), "marked");
}

#[test]
fn a_unit_the_key_adds_is_not_labelled_as_someone() {
    let said = verdict_of(|b| {
        b.units_mut().push(
            OrgUnit::new(id("desk"), "Owner")
                .with_parent(Some(id("ops")))
                .with_added_by(Some(id("scout"))),
        );
    });
    println!("UNIT labelled Owner: {said:?}");
    assert_ne!(said, Ok(true), "marked");
}
