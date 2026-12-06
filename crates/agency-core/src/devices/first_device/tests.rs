//! The rule for a first device approved from another org's device (agency#2736), on the production check.
//!
//! Proved here, over every combination of the parts below: `FirstDeviceCheck::check` takes an approval exactly when it
//! is for this account, adds a device to an org where the account has none, names an open request's key by its pairing
//! code without raising its custody, is fresh, and is signed by a device of this account whose key is kept in hardware
//! and that is listed in another org whose root key is on this node; and then it adds the device the approval names.
//! Assumed: `rooted_here` holds only the orgs whose root key this node holds (`is_root`, used by
//! `approve_first_device`), and the requests are this node's open ones (`open_requests`).
use super::*;
use agency_proto::org::{Person, Root};
use agency_proto::{AccountKey, Timestamp};
use proptest::prelude::*;

const NOW: &str = "2026-12-06T12:00:00Z";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn now() -> OffsetDateTime {
    agency_proto::clock::parse(NOW).unwrap()
}

fn at(seconds_ago: i64) -> Timestamp {
    Timestamp::parse(&agency_proto::clock::format(
        now() - agency_proto::clock::Duration::seconds(seconds_ago),
    ))
    .unwrap()
}

fn org(name: &str, people: Vec<Person>) -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    OrgDefinition::new(id(name), name.into(), root, NOW.into()).with_people(people)
}

fn person(name: &str, devices: Vec<Device>) -> Person {
    let key = AccountKey::from_seed([2; 32]).public();
    Person::new(id(name), name, id(name), key).with_devices(devices)
}

fn device(key: &AccountKey, custody: Option<Custody>) -> Device {
    let listed = Device::new(
        key.public().device_id(),
        "phone".into(),
        key.public(),
        at(0),
    );
    custody.map_or(listed.clone(), |custody| listed.with_custody(custody))
}

/// One approval and the world it is checked in, said by its parts.
#[derive(Clone, Debug)]
struct Case {
    approver_custody: Option<Custody>,
    approver_is_alices: bool,
    approver_org_rooted_here: bool,
    target_has_device: bool,
    for_alice: bool,
    is_add: bool,
    has_request: bool,
    request_is_a_guests: bool,
    request_custody: Option<Custody>,
    id_is_pairing_code: bool,
    added_custody: Option<Custody>,
    signed_by_approver: bool,
    seconds_ago: i64,
}

fn custody() -> impl Strategy<Value = Option<Custody>> {
    prop::option::of(prop_oneof![
        Just(Custody::File),
        Just(Custody::Browser),
        Just(Custody::Hardware)
    ])
}

/// True with the given chance: each part leans to the value that lets the approval through, so that most cases break
/// one rule or none, where uniform parts would almost never reach a case in which a single rule decides.
fn mostly(chance: f64) -> impl Strategy<Value = bool> {
    prop::bool::weighted(chance)
}

fn approver_custody() -> impl Strategy<Value = Option<Custody>> {
    prop_oneof![
        7 => Just(Some(Custody::Hardware)),
        1 => Just(Some(Custody::Browser)),
        1 => Just(Some(Custody::File)),
        1 => Just(None),
    ]
}

fn age() -> impl Strategy<Value = i64> {
    prop_oneof![
        6 => Just(0i64),
        1 => Just(3_600),
        1 => Just(3_601),
        1 => Just(-300),
        1 => Just(-301),
    ]
}

fn case() -> impl Strategy<Value = Case> {
    (
        (approver_custody(), mostly(0.85), mostly(0.85), mostly(0.15)),
        (
            mostly(0.85),
            mostly(0.85),
            mostly(0.85),
            custody(),
            mostly(0.15),
        ),
        (mostly(0.85), custody(), mostly(0.85), age()),
    )
        .prop_map(|(a, b, c)| Case {
            approver_custody: a.0,
            approver_is_alices: a.1,
            approver_org_rooted_here: a.2,
            target_has_device: a.3,
            for_alice: b.0,
            is_add: b.1,
            has_request: b.2,
            request_custody: b.3,
            request_is_a_guests: b.4,
            id_is_pairing_code: c.0,
            added_custody: c.1,
            signed_by_approver: c.2,
            seconds_ago: c.3,
        })
}

fn rank(custody: Option<Custody>) -> u8 {
    custody.unwrap_or(Custody::File).rank()
}

/// The rule, from its parts rather than from the check's code.
fn is_taken(case: &Case) -> bool {
    case.for_alice
        && !case.target_has_device
        && case.is_add
        && case.has_request
        && !case.request_is_a_guests
        && case.id_is_pairing_code
        && rank(case.added_custody) <= rank(case.request_custody)
        && case.approver_custody == Some(Custody::Hardware)
        && case.approver_is_alices
        && case.approver_org_rooted_here
        && case.signed_by_approver
        && (-300..=3_600).contains(&case.seconds_ago)
}

fn run(case: &Case) -> (std::result::Result<Device, Refused>, Device) {
    let phone = AccountKey::from_seed([3; 32]);
    let stranger = AccountKey::from_seed([4; 32]);
    let new_key = AccountKey::from_seed([5; 32]);
    let other_device = AccountKey::from_seed([6; 32]);
    let owner = if case.approver_is_alices {
        "alice"
    } else {
        "bob"
    };
    let home = org(
        "home",
        vec![person(owner, vec![device(&phone, case.approver_custody)])],
    );
    let target_devices = if case.target_has_device {
        vec![device(&other_device, Some(Custody::Hardware))]
    } else {
        vec![]
    };
    let target = org("work", vec![person("alice", target_devices)]);
    let rooted: Vec<&OrgDefinition> = if case.approver_org_rooted_here {
        vec![&home, &target]
    } else {
        vec![&target]
    };
    let requests = if case.has_request {
        vec![DeviceRequestRecord {
            label: "laptop".into(),
            public_key: new_key.public(),
            requested_at: NOW.into(),
            guest: case
                .request_is_a_guests
                .then(|| agency_proto::client::GuestRef {
                    member: id("carol"),
                    org: id("work"),
                }),
            custody: case.request_custody,
            via: None,
        }]
    } else {
        vec![]
    };
    let mut added = device(&new_key, case.added_custody);
    if !case.id_is_pairing_code {
        added.id = stranger.public().device_id();
    }
    let op = if case.is_add {
        DeviceOp::Add {
            device: Box::new(added.clone()),
        }
    } else {
        DeviceOp::Remove {
            device: added.id.clone(),
        }
    };
    let change = DeviceChange {
        org: id("work"),
        account: id(if case.for_alice { "alice" } else { "carol" }),
        op,
        at: at(case.seconds_ago),
    };
    let key = if case.signed_by_approver {
        &phone
    } else {
        &stranger
    };
    let approval = Signed::sign(Kind::Device, change, phone.public().device_id(), key).unwrap();
    let check = FirstDeviceCheck {
        account: &id("alice"),
        target: &target,
        rooted_here: &rooted,
        requests: &requests,
        now: now(),
    };
    (check.check(&approval), added)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]
    #[test]
    fn a_first_device_is_approved_exactly_by_a_fresh_hardware_approval_of_this_account_from_an_org_rooted_here(case in case()) {
        let (checked, added) = run(&case);
        prop_assert_eq!(checked.is_ok(), is_taken(&case), "{:?} gave {:?}", case, checked);
        if let Ok(device) = checked {
            prop_assert_eq!(device, added);
        }
    }
}

#[test]
fn a_browser_or_a_file_never_approves_and_the_refusal_says_so() {
    let base = Case {
        approver_custody: Some(Custody::Hardware),
        approver_is_alices: true,
        approver_org_rooted_here: true,
        target_has_device: false,
        for_alice: true,
        is_add: true,
        has_request: true,
        request_is_a_guests: false,
        request_custody: Some(Custody::Browser),
        id_is_pairing_code: true,
        added_custody: Some(Custody::Browser),
        signed_by_approver: true,
        seconds_ago: 0,
    };
    assert!(run(&base).0.is_ok());
    for custody in [Some(Custody::Browser), Some(Custody::File), None] {
        let case = Case {
            approver_custody: custody,
            ..base.clone()
        };
        assert_eq!(run(&case).0, Err(Refused::NotTrusted), "{custody:?}");
    }
    let elsewhere = Case {
        approver_org_rooted_here: false,
        ..base.clone()
    };
    assert_eq!(run(&elsewhere).0, Err(Refused::NotTrusted));
    let has_one = Case {
        target_has_device: true,
        ..base
    };
    assert_eq!(run(&has_one).0, Err(Refused::HasDevice));
}

#[test]
fn every_refusal_is_a_fixed_sentence_without_a_key_or_an_id() {
    let all = [
        Refused::OtherAccount,
        Refused::NotMember,
        Refused::HasDevice,
        Refused::NotAnAdd,
        Refused::NoRequest,
        Refused::WrongCode,
        Refused::Raised,
        Refused::NotTrusted,
        Refused::NotFresh,
    ];
    for one in all {
        let words = one.words();
        assert!(!words.contains("d-") && !words.contains('{'), "{words}");
    }
}
