//! #2038: a device added to a member in the reach (erin, in ops) is arming. No test of the PR adds one, so a mutant
//! that drops `Arming::DeviceAdded` survives every test.
mod common;
use agency_proto::agent_unit_keys::{check_agent_change, Arming};
use agency_proto::keys::AccountKey;
use agency_proto::org::{Device, OrgDefinition};
use agency_proto::Timestamp;
use common::agent_unit_key_vectors::*;
use common::*;

#[test]
fn a_device_added_to_a_member_in_the_reach_is_arming() {
    let root = AccountKey::from_seed([1; 32]);
    let base = agent_delegated(&root, &genesis(&root));
    let mut after = OrgDefinition::successor_of(&base, AT.into());
    let erin = after
        .people
        .iter_mut()
        .find(|one| one.id == id("erin"))
        .expect("erin is in ops");
    let device = Device::new(
        id("laptop"),
        "Laptop".into(),
        AccountKey::from_seed([0x77; 32]).public(),
        Timestamp::parse("2026-12-03T12:00:00Z").unwrap(),
    );
    erin.devices = [erin.devices.clone(), vec![device]].concat();
    let verdict = check_agent_change(&base.body, &after, &scout_delegation()).expect("in reach");
    assert_eq!(verdict.arming, vec![Arming::DeviceAdded(id("erin"))]);
}
