//! Tests of the device key rules: who may add or remove a device, which keys may never be device keys,
//! and that only a member's own, unrevoked device signs a decision.
use agency_proto::device::{check_device_change, envelope_signer};
use agency_proto::org::Root;
use agency_proto::{
    clock, AccountKey, Device, DeviceChange, DeviceOp, Envelope, EnvelopeId, EnvelopeKind, Id,
    Kind, OrgDefinition, Payload, Person, Signed, Timestamp,
};
use proptest::prelude::*;

const AT: &str = "2026-11-24T12:00:00Z";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn now() -> clock::OffsetDateTime {
    clock::parse(AT).unwrap()
}

fn person(account: &str, key: &AccountKey) -> Person {
    Person::new(
        id(account),
        account.to_uppercase(),
        id(account),
        key.public(),
    )
}

/// Keys of one test org: alice is the root, bob a member; each has an account key on their node.
struct Keys {
    alice: AccountKey,
    bob: AccountKey,
}

fn org(keys: &Keys) -> OrgDefinition {
    OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), keys.alice.public()),
        AT.into(),
    )
    .with_people(vec![person("alice", &keys.alice), person("bob", &keys.bob)])
}

/// A device named by its key's pairing code, as every add names it, with `name` as its label.
fn device(name: &str, key: &AccountKey) -> Device {
    Device::new(
        code(key),
        name.into(),
        key.public(),
        Timestamp::parse(AT).unwrap(),
    )
}

fn change(account: &str, op: DeviceOp) -> DeviceChange {
    DeviceChange {
        org: id("acme"),
        account: id(account),
        op,
        at: Timestamp::parse(AT).unwrap(),
    }
}

/// A device's id: its key's pairing code.
fn code(key: &AccountKey) -> Id {
    key.public().device_id()
}

/// Signed by an account's key, named by the account.
fn signed(change: DeviceChange, account: &str, key: &AccountKey) -> Signed<DeviceChange> {
    Signed::sign(Kind::Device, change, id(account), key).unwrap()
}

/// Signed by the device whose key `key` is.
fn by(change: DeviceChange, key: &AccountKey) -> Signed<DeviceChange> {
    Signed::sign(Kind::Device, change, code(key), key).unwrap()
}

/// The sentence of a refused change.
fn refusal(current: &OrgDefinition, change: &Signed<DeviceChange>) -> String {
    check_device_change(current, change, now()).unwrap_err()
}

fn add(account: &str, new: Device) -> DeviceChange {
    change(
        account,
        DeviceOp::Add {
            device: Box::new(new),
        },
    )
}

fn keys() -> Keys {
    Keys {
        alice: AccountKey::generate(),
        bob: AccountKey::generate(),
    }
}

/// bob's org with his first device, `laptop`, added with his account key.
fn with_laptop(keys: &Keys, laptop: &AccountKey) -> OrgDefinition {
    let first = signed(add("bob", device("laptop", laptop)), "bob", &keys.bob);
    check_device_change(&org(keys), &first, now()).unwrap()
}

#[test]
fn the_account_key_adds_only_the_first_device() {
    let keys = keys();
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    let current = with_laptop(&keys, &laptop);
    assert_eq!(
        current
            .device(&id("bob"), &code(&laptop))
            .unwrap()
            .1
            .public_key,
        laptop.public()
    );

    let by_account = signed(add("bob", device("phone", &phone)), "bob", &keys.bob);
    assert!(
        check_device_change(&current, &by_account, now()).is_err(),
        "once bob has a device, his account key cannot add another"
    );
    let by_laptop = by(add("bob", device("phone", &phone)), &laptop);
    let next = check_device_change(&current, &by_laptop, now()).unwrap();
    assert!(next.device(&id("bob"), &code(&phone)).is_some());

    let remove_by_account = signed(
        change(
            "bob",
            DeviceOp::Remove {
                device: code(&laptop),
            },
        ),
        "bob",
        &keys.bob,
    );
    assert!(check_device_change(&current, &remove_by_account, now()).is_err());
}

#[test]
fn a_change_is_signed_by_the_device_it_names() {
    let keys = keys();
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    let current = with_laptop(&keys, &laptop);
    let wrong_key = Signed::sign(
        Kind::Device,
        add("bob", device("phone", &phone)),
        code(&laptop),
        &phone,
    )
    .unwrap();
    assert!(check_device_change(&current, &wrong_key, now()).is_err());
    let unknown = by(add("bob", device("phone", &phone)), &phone);
    assert!(check_device_change(&current, &unknown, now()).is_err());
    let others = by(add("alice", device("phone", &phone)), &laptop);
    assert!(
        check_device_change(&current, &others, now()).is_err(),
        "bob's device cannot add a device for alice"
    );
    let as_envelope = Signed::sign(
        Kind::Envelope,
        add("bob", device("phone", &phone)),
        code(&laptop),
        &laptop,
    )
    .unwrap();
    assert!(
        check_device_change(&current, &as_envelope, now()).is_err(),
        "a signature of another kind does not count"
    );
}

#[test]
fn refuses_changes_for_other_orgs_strangers_and_out_of_time() {
    let keys = keys();
    let laptop = AccountKey::generate();
    let mut other_org = add("bob", device("laptop", &laptop));
    other_org.org = id("other");
    let mut stale = add("bob", device("laptop", &laptop));
    stale.at = Timestamp::parse("2026-11-16T12:00:00Z").unwrap();
    let mut ahead = add("bob", device("laptop", &laptop));
    ahead.at = Timestamp::parse("2026-11-24T12:10:00Z").unwrap();
    let carol = AccountKey::generate();
    let cases = [
        ("another org", signed(other_org, "bob", &keys.bob)),
        ("8 days old", signed(stale, "bob", &keys.bob)),
        ("10 minutes ahead", signed(ahead, "bob", &keys.bob)),
        (
            "not a member",
            signed(add("carol", device("laptop", &laptop)), "carol", &carol),
        ),
    ];
    for (name, change) in cases {
        assert!(
            check_device_change(&org(&keys), &change, now()).is_err(),
            "{name}"
        );
    }
}

#[test]
fn node_keys_and_repeated_keys_are_never_device_keys() {
    let keys = keys();
    let laptop = AccountKey::generate();
    let current = with_laptop(&keys, &laptop);
    let cases = [
        (
            "bob's account key",
            device("phone", &keys.bob),
            ACCOUNT_OR_ROOT,
        ),
        (
            "the root key",
            device("phone", &keys.alice),
            ACCOUNT_OR_ROOT,
        ),
        (
            "a key already on a device",
            device("phone", &laptop),
            SAME_KEY,
        ),
        (
            "an empty label",
            {
                let mut unnamed = device("phone", &AccountKey::generate());
                unnamed.label = String::new();
                unnamed
            },
            LABEL,
        ),
    ];
    for (name, new, words) in cases {
        let change = by(add("bob", new), &laptop);
        assert_eq!(
            refusal(&current, &change),
            words,
            "{name}: refused with its own words"
        );
    }
    let alice_first = signed(add("alice", device("phone", &laptop)), "alice", &keys.alice);
    assert!(
        check_device_change(&current, &alice_first, now()).is_err(),
        "a key on bob's device cannot also be alice's"
    );
}

/// The words of each cause `validate_devices` refuses a definition for.
const LABEL: &str =
    "a device's label is empty, longer than 80 characters, or holds a control character";
const ACCOUNT_OR_ROOT: &str = "a device's key is an account key or the root key";
const REVOKED: &str =
    "a device's key was removed from the org and is revoked: the device needs a new key";
const SAME_KEY: &str = "two devices have the same key";
const SAME_ID: &str = "a person has two devices with the same id";

#[test]
fn two_devices_of_a_person_under_one_id_are_refused_with_their_own_words() {
    let keys = keys();
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    let mut twin = device("phone", &phone);
    twin.id = code(&laptop);
    let bob = person("bob", &keys.bob).with_devices(vec![device("laptop", &laptop), twin]);
    let definition = org(&keys).with_people(vec![person("alice", &keys.alice), bob]);
    assert_eq!(definition.validate().unwrap_err(), SAME_ID);
}

/// bob's definition with two devices and the one defect `defect` names (none for 5), and the words it is refused with.
fn with_defect(defect: u8, label: &str) -> (OrgDefinition, Option<&'static str>) {
    let keys = keys();
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    let mut second = device(label, &phone);
    let mut revoked = vec![];
    let words = match defect {
        0 => {
            second.label = String::new();
            Some(LABEL)
        }
        1 => {
            second.public_key = keys.bob.public();
            Some(ACCOUNT_OR_ROOT)
        }
        2 => {
            revoked.push(phone.public());
            Some(REVOKED)
        }
        3 => {
            second.public_key = laptop.public();
            Some(SAME_KEY)
        }
        4 => {
            second.id = code(&laptop);
            Some(SAME_ID)
        }
        _ => None,
    };
    let bob = person("bob", &keys.bob).with_devices(vec![device("laptop", &laptop), second]);
    let mut definition = org(&keys).with_people(vec![person("alice", &keys.alice), bob]);
    definition.revoked = revoked;
    (definition, words)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    /// Whatever the label of a well-formed device, a definition with one defect among its devices is refused with
    /// that defect's own words, and one with none is taken.
    #[test]
    fn each_device_defect_is_refused_with_its_own_words(defect in 0u8..6, label in "[A-Za-z][A-Za-z0-9 ]{0,40}") {
        let (definition, words) = with_defect(defect, &label);
        let refused = definition.validate().err();
        prop_assert_eq!(refused.as_deref(), words);
    }
}

#[test]
fn a_removed_device_is_revoked_for_good() {
    let keys = keys();
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    let current = with_laptop(&keys, &laptop);
    let add_phone = by(add("bob", device("phone", &phone)), &laptop);
    let two = check_device_change(&current, &add_phone, now()).unwrap();
    let lost = by(
        change(
            "bob",
            DeviceOp::Remove {
                device: code(&phone),
            },
        ),
        &laptop,
    );
    let one = check_device_change(&two, &lost, now()).unwrap();
    assert!(one.device(&id("bob"), &code(&phone)).is_none());
    assert!(one.revoked.contains(&phone.public()));

    let back = by(add("bob", device("phone again", &phone)), &laptop);
    assert_eq!(
        refusal(&one, &back),
        REVOKED,
        "a revoked key cannot come back, and the refusal says the device needs a new key"
    );
    let by_lost = by(
        add("bob", device("tablet", &AccountKey::generate())),
        &phone,
    );
    assert!(check_device_change(&one, &by_lost, now()).is_err());
    assert!(envelope_signer(&one, &decision(code(&phone).as_str(), &phone)).is_err());
}

fn decision(signer: &str, key: &AccountKey) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([1; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: "r-1".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("a".into()),
            seen: None,
        },
        account: id("bob"),
        at: AT.into(),
    };
    Signed::sign(Kind::Envelope, body, id(signer), key).unwrap()
}

#[test]
fn only_a_members_own_device_signs_a_decision() {
    let keys = keys();
    let laptop = AccountKey::generate();
    let current = with_laptop(&keys, &laptop);
    assert_eq!(
        envelope_signer(&current, &decision(code(&laptop).as_str(), &laptop))
            .map(|person| &person.id),
        Ok(&id("bob"))
    );
    assert!(
        envelope_signer(&current, &decision("bob", &keys.bob)).is_err(),
        "the account key, which bob's node holds, does not sign decisions"
    );
    assert!(envelope_signer(
        &current,
        &decision(code(&laptop).as_str(), &AccountKey::generate())
    )
    .is_err());

    let alice_laptop = AccountKey::generate();
    let first = signed(
        add("alice", device("desk", &alice_laptop)),
        "alice",
        &keys.alice,
    );
    let both = check_device_change(&current, &first, now()).unwrap();
    assert!(
        envelope_signer(
            &both,
            &decision(code(&alice_laptop).as_str(), &alice_laptop)
        )
        .is_err(),
        "alice's device cannot decide as bob"
    );
}

#[test]
fn pairing_codes_are_twelve_hex_characters_in_groups() {
    let key = AccountKey::from_seed([9; 32]).public();
    let code = key.pairing_code();
    assert_eq!(code.len(), 14);
    assert_eq!(code.replace('-', ""), key.fingerprint()[..12]);
    assert_eq!(code.matches('-').count(), 2);
}

/// A version signed before the rule may list a device under another id. It stays valid as it is: its devices still
/// sign, and such a device can still be removed. Only a new add is held to the rule.
#[test]
fn a_device_listed_under_another_id_stays_and_can_be_removed() {
    let keys = keys();
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    let listed = Device::new(
        id("laptop"),
        "Laptop".into(),
        laptop.public(),
        Timestamp::parse(AT).unwrap(),
    );
    let earlier = org(&keys).with_people(vec![
        person("alice", &keys.alice),
        person("bob", &keys.bob).with_devices(vec![listed]),
    ]);
    earlier.validate().unwrap();
    assert_eq!(
        envelope_signer(&earlier, &decision("laptop", &laptop)).map(|person| &person.id),
        Ok(&id("bob"))
    );
    let add_phone = Signed::sign(
        Kind::Device,
        add("bob", device("phone", &phone)),
        id("laptop"),
        &laptop,
    )
    .unwrap();
    let two = check_device_change(&earlier, &add_phone, now()).unwrap();
    let remove = by(
        change(
            "bob",
            DeviceOp::Remove {
                device: id("laptop"),
            },
        ),
        &phone,
    );
    let one = check_device_change(&two, &remove, now()).unwrap();
    assert!(one.device(&id("bob"), &id("laptop")).is_none());
}

fn other_id() -> impl Strategy<Value = Option<u8>> {
    prop::option::of(any::<u8>())
}

proptest! {
    /// An add is taken exactly when the added device's id is its own key's pairing code: not another key's, nor a
    /// name. Everything else about the add is one the rules take.
    #[test]
    fn an_add_is_taken_exactly_when_its_id_is_its_keys_pairing_code(
        seed in any::<[u8; 32]>(),
        other in other_id(),
        is_a_name in any::<bool>(),
    ) {
        let keys = Keys { alice: AccountKey::from_seed([1; 32]), bob: AccountKey::from_seed([2; 32]) };
        let new = AccountKey::from_seed(seed);
        prop_assume!(new.public() != keys.alice.public() && new.public() != keys.bob.public());
        let named = match (other, is_a_name) {
            (_, true) => id("tablet"),
            (Some(byte), false) => code(&AccountKey::from_seed([byte; 32])),
            (None, false) => code(&new),
        };
        let added = Device::new(named.clone(), "Tablet".into(), new.public(), Timestamp::parse(AT).unwrap());
        let first = signed(add("bob", added), "bob", &keys.bob);
        let checked = check_device_change(&org(&keys), &first, now());
        prop_assert_eq!(checked.is_ok(), named == code(&new), "{:?} for {}: {:?}", named, code(&new), checked);
        if let Err(sentence) = checked {
            prop_assert_eq!(sentence, "the added device's id is not its key's pairing code");
        }
    }
}
