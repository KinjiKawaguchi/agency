//! The rule for a first device approved from another org's device (agency#2736), on the production check.
//!
//! Proved here, over every combination of the parts below: `FirstDeviceCheck::check` takes an approval exactly when it
//! is for this account, adds a device to an org where the account has none, names an open request's key by its pairing
//! code without raising its custody, is fresh, was not taken before, and is signed by a device of this account whose
//! key is kept in hardware and that is listed in another org whose root key is on this node; and then it adds the
//! device the approval names. Assumed: `rooted_here` holds only the orgs whose root key this node holds (`holds_root`,
//! used by `approve_first_device`), the requests are this node's open ones (`open_requests`), and `taken` holds every
//! approval taken while it is fresh (`take`, and `a_taken_approval_is_kept_while_it_is_fresh`).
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
    already_taken: bool,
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
        (mostly(0.85), custody(), mostly(0.85), age(), mostly(0.15)),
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
            already_taken: c.4,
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
        && !case.already_taken
}

fn run(case: &Case) -> (std::result::Result<Device, Refused>, Device) {
    let (mut uses, added) = uses_of(case, &[], &[now()]);
    (uses.remove(0), added)
}

/// The keys a test may put in the target org's revoked list, by index.
fn known_keys() -> [AccountKey; 4] {
    [3, 4, 5, 6].map(|seed| AccountKey::from_seed([seed; 32]))
}

/// The case's approval checked at each of `times`, in the target org with `revoked` added to its revoked keys. Each
/// use the check passes is recorded as taken before the next, as `take` records it.
fn uses_of(
    case: &Case,
    revoked: &[agency_proto::PublicKey],
    times: &[OffsetDateTime],
) -> (Vec<std::result::Result<Device, Refused>>, Device) {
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
    let mut target = org("work", vec![person("alice", target_devices)]);
    target.revoked = revoked.to_vec();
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
    // Another approval is always taken already, so that the check is seen to tell this one from it.
    let this = approval_digest(&approval).unwrap();
    let other = "0".repeat(64);
    let first: BTreeMap<String, String> = [(other, NOW.to_owned())]
        .into_iter()
        .chain(case.already_taken.then(|| (this.clone(), NOW.to_owned())))
        .collect();
    let (uses, _) = times.iter().fold((vec![], first), |(uses, taken), &at| {
        let check = FirstDeviceCheck {
            account: &id("alice"),
            target: &target,
            rooted_here: &rooted,
            requests: &requests,
            taken: &taken,
            now: at,
        };
        let checked = check.check(&approval);
        let taken = if checked.is_ok() {
            keep_taken(taken, this.clone(), at)
        } else {
            taken
        };
        (uses.into_iter().chain([checked]).collect::<Vec<_>>(), taken)
    });
    (uses, added)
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
        already_taken: false,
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
        Refused::Taken,
    ];
    for one in all {
        let words = one.words();
        assert!(!words.contains("d-") && !words.contains('{'), "{words}");
    }
}

#[test]
fn the_same_body_is_the_same_approval_whatever_signs_it_and_another_body_is_not() {
    let base = || {
        run(&Case {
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
            already_taken: true,
        })
    };
    assert_eq!(base().0, Err(Refused::Taken));
    let key = AccountKey::from_seed([3; 32]);
    let change = DeviceChange {
        org: id("work"),
        account: id("alice"),
        op: DeviceOp::Remove {
            device: id("d-one"),
        },
        at: at(0),
    };
    let signed = Signed::sign(Kind::Device, change.clone(), id("d-two"), &key).unwrap();
    let resigned = Signed::sign(
        Kind::Device,
        change.clone(),
        id("d-three"),
        &AccountKey::from_seed([9; 32]),
    )
    .unwrap();
    assert_eq!(
        approval_digest(&signed),
        approval_digest(&resigned),
        "the signature is not part of it"
    );
    let later = DeviceChange {
        at: at(1),
        ..change
    };
    let other = Signed::sign(Kind::Device, later, id("d-two"), &key).unwrap();
    assert_ne!(
        approval_digest(&signed),
        approval_digest(&other),
        "a body that differs is another approval"
    );
}

proptest! {
    /// An approval fresh when it was taken, at `signed` seconds before it, is still kept at a later write while it is
    /// fresh; once the replay window is over it is dropped, so the file stays bounded.
    #[test]
    fn a_taken_approval_is_kept_while_it_is_fresh(
        signed in -agency_proto::message::MAX_AHEAD_SECONDS..=agency_proto::message::MAX_AGE_SECONDS,
        later in 0i64..3 * agency_proto::message::REPLAY_WINDOW_SECONDS,
    ) {
        let taken_at = now();
        let approval_at = agency_proto::clock::format(taken_at - agency_proto::clock::Duration::seconds(signed));
        let written_at = taken_at + agency_proto::clock::Duration::seconds(later);
        let first = keep_taken(BTreeMap::new(), "this".into(), taken_at);
        let kept = keep_taken(first, "next".into(), written_at);
        if is_fresh_at(&approval_at, written_at) {
            prop_assert!(kept.contains_key("this"), "{approval_at} at {written_at}: {kept:?}");
        }
        prop_assert_eq!(
            kept.contains_key("this"),
            later <= agency_proto::message::REPLAY_WINDOW_SECONDS,
            "{:?}", kept
        );
        prop_assert!(kept.contains_key("next"));
    }
}

proptest! {
    /// A signed body is taken at most once: after a first use the check passes, any second use of it is refused, at
    /// any later time and whatever keys the org has revoked. Single use rests on the record of approvals taken, not on
    /// the revoked list.
    #[test]
    fn a_second_use_of_the_same_signed_body_is_refused_whatever_the_revoked_list_holds(
        signed in -agency_proto::message::MAX_AHEAD_SECONDS..=agency_proto::message::MAX_AGE_SECONDS,
        later in 0i64..2 * agency_proto::message::REPLAY_WINDOW_SECONDS,
        revoked in prop::collection::vec(any::<bool>(), 4),
    ) {
        let case = Case {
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
            seconds_ago: signed,
            already_taken: false,
        };
        let revoked: Vec<agency_proto::PublicKey> = known_keys()
            .iter()
            .zip(&revoked)
            .filter(|(_, is_revoked)| **is_revoked)
            .map(|(key, _)| key.public())
            .collect();
        let second = now() + agency_proto::clock::Duration::seconds(later);
        let (uses, _) = uses_of(&case, &revoked, &[now(), second]);
        prop_assert!(uses[0].is_ok(), "the first use: {:?}", uses[0]);
        prop_assert!(
            matches!(uses[1], Err(Refused::Taken | Refused::NotFresh)),
            "the second use, {later} s later, with {} keys revoked: {:?}",
            revoked.len(),
            uses[1]
        );
    }
}
