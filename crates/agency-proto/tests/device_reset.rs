//! The root's reset of a person's devices (docs/protocol.md, "A person whose every device is lost"): over generated
//! orgs, a reset only removes. The member loses every device and each key goes to `revoked`; no key is added to any
//! device list, and no other member, and nothing else of the org, changes. A member that is hosted, has no device, or
//! is not in the org is refused. Each property has a mutation that breaks it (the table in the pull request).
use agency_proto::device::check_device_change;
use agency_proto::{
    reset_devices, AccountKey, Device, DeviceChange, DeviceOp, Kind, OrgDefinition, Person,
    PublicKey, ResetRefusal, Signed, Timestamp,
};
use proptest::prelude::*;
use std::collections::BTreeSet;
mod common;
use common::*;

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn device(seed: u8) -> Device {
    let key = key(seed);
    Device::new(
        key.device_id(),
        format!("device {seed}"),
        key,
        Timestamp::parse(AT).unwrap(),
    )
}

/// What one member of a generated org is: hosted or not, and how many devices it lists.
#[derive(Clone, Debug)]
struct Member {
    is_hosted: bool,
    devices: usize,
}

fn members() -> impl Strategy<Value = Vec<Member>> {
    prop::collection::vec(
        (any::<bool>(), 0usize..5).prop_map(|(is_hosted, devices)| Member {
            is_hosted,
            // A hosted member lists at least one device, as a definition takes it.
            devices: if is_hosted { devices.max(1) } else { devices },
        }),
        1..5,
    )
}

/// The member `index` is `m<index>`, its devices' keys are numbered by member and device, so that none is shared; the
/// keys some earlier removal revoked are other keys.
fn org_of(members: &[Member], earlier_revoked: usize) -> OrgDefinition {
    let mut body = genesis(&AccountKey::from_seed([7u8; 32])).body;
    for (index, member) in members.iter().enumerate() {
        let who = id(&format!("m{index}"));
        let devices = (0..member.devices)
            .map(|one| device(20 + (index * 5 + one) as u8))
            .collect();
        body.people.push(if member.is_hosted {
            Person::hosted(who, format!("M {index}"), devices)
        } else {
            Person::new(
                who.clone(),
                format!("M {index}"),
                who,
                key(100 + index as u8),
            )
            .with_devices(devices)
        });
    }
    body.revoked = (0..earlier_revoked)
        .map(|one| key(200 + one as u8))
        .collect();
    body
}

fn device_keys(body: &OrgDefinition) -> BTreeSet<String> {
    body.people
        .iter()
        .flat_map(|person| person.devices.iter().map(|one| one.public_key.encoded()))
        .collect()
}

proptest! {
    /// The member loses every device and each key goes to `revoked`; the keys revoked before stay, and none is there twice.
    #[test]
    fn a_reset_removes_the_members_devices_and_revokes_each_key(
        members in members(), chosen in 0usize..5, earlier in 0usize..3,
    ) {
        let chosen = chosen % members.len();
        prop_assume!(!members[chosen].is_hosted && members[chosen].devices > 0);
        let before = org_of(&members, earlier);
        let who = id(&format!("m{chosen}"));
        let had: Vec<PublicKey> = before.member(&who).unwrap().devices.iter().map(|one| one.public_key.clone()).collect();

        let after = reset_devices(&before, &who).unwrap();

        prop_assert!(after.member(&who).unwrap().devices.is_empty());
        for key in &had {
            prop_assert!(after.revoked.contains(key));
        }
        prop_assert_eq!(after.revoked.len(), before.revoked.len() + had.len());
        prop_assert_eq!(&after.revoked[..before.revoked.len()], &before.revoked[..]);
        let unique: BTreeSet<_> = after.revoked.iter().map(PublicKey::encoded).collect();
        prop_assert_eq!(unique.len(), after.revoked.len());
    }

    /// It only removes: no device key is in the result that was not in the definition, no other member changes, and
    /// nothing of the org but the member's devices and the revoked list does.
    #[test]
    fn a_reset_adds_no_key_and_changes_nothing_else(
        members in members(), chosen in 0usize..5,
    ) {
        let chosen = chosen % members.len();
        prop_assume!(!members[chosen].is_hosted && members[chosen].devices > 0);
        let before = org_of(&members, 0);
        let who = id(&format!("m{chosen}"));

        let after = reset_devices(&before, &who).unwrap();

        prop_assert!(device_keys(&after).is_subset(&device_keys(&before)));
        for (was, now) in before.people.iter().zip(&after.people) {
            if was.id == who {
                let mut kept = was.clone();
                kept.devices.clear();
                prop_assert_eq!(&kept, now);
            } else {
                prop_assert_eq!(was, now);
            }
        }
        let mut same = after.clone();
        same.people = before.people.clone();
        same.revoked = before.revoked.clone();
        prop_assert_eq!(same, before);
    }

    /// A second reset has nothing to remove, and the result is a definition no listed device of which is revoked.
    #[test]
    fn a_reset_is_not_repeated_and_leaves_no_revoked_key_listed(
        members in members(), chosen in 0usize..5,
    ) {
        let chosen = chosen % members.len();
        prop_assume!(!members[chosen].is_hosted && members[chosen].devices > 0);
        let who = id(&format!("m{chosen}"));
        let after = reset_devices(&org_of(&members, 0), &who).unwrap();

        prop_assert_eq!(reset_devices(&after, &who), Err(ResetRefusal::NoDevice));
        for person in &after.people {
            for listed in &person.devices {
                prop_assert!(!after.revoked.contains(&listed.public_key));
            }
        }
    }

    /// A hosted member, a member with no device and an account that is no member are refused, and the answer is the
    /// refusal for that state alone.
    #[test]
    fn a_member_that_cannot_be_reset_is_refused_for_its_own_reason(
        members in members(), chosen in 0usize..5,
    ) {
        let chosen = chosen % members.len();
        let before = org_of(&members, 0);
        let who = id(&format!("m{chosen}"));
        let expected = if members[chosen].is_hosted {
            ResetRefusal::Hosted
        } else if members[chosen].devices == 0 {
            ResetRefusal::NoDevice
        } else {
            prop_assert!(reset_devices(&before, &who).is_ok());
            return Ok(());
        };
        prop_assert_eq!(reset_devices(&before, &who), Err(expected));
        prop_assert_eq!(reset_devices(&before, &id("nobody")), Err(ResetRefusal::NotAMember));
    }
}

#[test]
fn a_key_already_revoked_is_not_revoked_twice() {
    let mut before = org_of(
        &[Member {
            is_hosted: false,
            devices: 2,
        }],
        0,
    );
    // A definition that lists a revoked key on a device is one nodes refuse; the reset still keeps the list a set.
    before
        .revoked
        .push(before.people.last().unwrap().devices[0].public_key.clone());
    let after = reset_devices(&before, &id("m0")).unwrap();
    assert_eq!(after.revoked.len(), 2);
}

#[test]
fn the_root_that_is_a_member_is_reset_like_any_other() {
    let mut before = genesis(&AccountKey::from_seed([7u8; 32])).body;
    before.people[0].devices = vec![device(20)];
    let who = before.people[0].id.clone();
    let after = reset_devices(&before, &who).unwrap();
    assert!(after.people[0].devices.is_empty());
    assert_eq!(
        after.root, before.root,
        "the root key and account are not touched"
    );
}

#[test]
fn the_refusals_say_what_to_do() {
    let words = |refusal: ResetRefusal| refusal.to_string();
    assert!(words(ResetRefusal::Hosted).contains("guest-remove --to-seat"));
    assert!(words(ResetRefusal::NoDevice).contains("first device with their account key"));
}

#[test]
fn the_refusal_of_a_change_no_listed_device_signed_names_the_way_back() {
    let before = org_of(
        &[Member {
            is_hosted: false,
            devices: 1,
        }],
        0,
    );
    let stranger = AccountKey::from_seed([9; 32]);
    let body = DeviceChange {
        org: id("acme"),
        account: id("m0"),
        op: DeviceOp::Add {
            device: Box::new(device(50)),
        },
        at: Timestamp::parse(AT).unwrap(),
    };
    let signed =
        Signed::sign(Kind::Device, body, stranger.public().device_id(), &stranger).unwrap();

    let refused = check_device_change(&before, &signed, clock_at(AT)).unwrap_err();

    assert!(
        refused.contains("not signed by one of the person's devices"),
        "{refused}"
    );
    assert!(refused.contains("agency device-reset"), "{refused}");
    assert!(refused.contains("account key"), "{refused}");
}

fn clock_at(raw: &str) -> time::OffsetDateTime {
    agency_proto::clock::parse(raw).unwrap()
}
