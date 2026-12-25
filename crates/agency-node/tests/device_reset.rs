//! The root's reset of a person's devices (docs/protocol.md, "A person whose every device is lost"): a person whose
//! only device key is lost gets a working device again through the root, without making the org again; the reset
//! signs with the root key alone and touches no other member; and it is refused for a node that does not hold the root
//! key, an account that is no member, a member with no device and a hosted member.
mod common;

use agency_core::audit::org_history;
use agency_core::device_reset::{devices_to_reset, reset_member_devices};
use agency_core::devices::{add_device, Added, DeviceSigner};
use agency_core::ports::RootKeys;
use agency_core::ErrorKind;
use agency_proto::{AccountKey, Kind};
use common::guests::with_guest;
use common::{alice, device, id, joined_bob, Running};

fn version(running: &Running) -> u64 {
    current(running).body.version
}

fn current(running: &Running) -> agency_proto::org::SignedOrg {
    running.node.store().load_org(&id("acme")).unwrap().unwrap()
}

fn listed(running: &Running, member: &str) -> Vec<String> {
    let doc = current(running);
    let person = doc.body.member(&id(member)).unwrap();
    person
        .devices
        .iter()
        .map(|one| one.id.to_string())
        .collect()
}

#[tokio::test]
async fn a_person_whose_only_device_key_is_lost_adds_a_device_again_without_making_the_org_again() {
    let (alice, _) = alice().await;
    let lost = device(&alice).await;
    let before = version(&alice);
    let laptop = AccountKey::generate();
    let refused = add_device(&alice.node, "Laptop", &laptop.public(), None)
        .await
        .unwrap();
    assert!(matches!(refused[0].1, Added::NeedsDevice), "{refused:?}");

    let doc = reset_member_devices(&alice.node, &id("acme"), &id("alice")).unwrap();

    assert_eq!(doc.body.version, before + 1, "one version");
    assert!(listed(&alice, "alice").is_empty());
    assert!(
        doc.body.revoked.contains(&lost.public()),
        "the lost key never signs again"
    );
    let added = add_device(&alice.node, "Laptop", &laptop.public(), None)
        .await
        .unwrap();
    assert!(matches!(added[0].1, Added::Done(_)), "{added:?}");
    assert_eq!(
        listed(&alice, "alice"),
        [laptop.public().device_id().to_string()]
    );
    assert_eq!(version(&alice), before + 2);
    let laptop_id = laptop.public().device_id();
    let by_laptop = DeviceSigner {
        id: &laptop_id,
        key: &laptop,
    };
    let again = add_device(&alice.node, "Old", &lost.public(), Some(&by_laptop))
        .await
        .unwrap();
    assert!(
        matches!(again[0].1, Added::Failed(_)),
        "a revoked key is not added back: {again:?}"
    );
}

#[tokio::test]
async fn the_reset_is_signed_by_the_root_key_alone_with_the_presence_it_asks() {
    let (alice, _) = alice().await;
    device(&alice).await;
    let before_signed = alice.root_keys.signed();
    alice.root_keys.ask_presence(true);

    let doc = reset_member_devices(&alice.node, &id("acme"), &id("alice")).unwrap();

    assert_eq!(
        alice.root_keys.signed(),
        before_signed + 1,
        "the root key signed it, once"
    );
    let prompts = alice.root_keys.prompts();
    assert_eq!(prompts.len(), 1, "{prompts:?}");
    assert!(
        prompts[0].contains("remove device"),
        "the prompt names what it signs: {prompts:?}"
    );
    assert!(
        doc.verify(Kind::Org, &doc.body.root.public_key),
        "the root key's signature"
    );
    assert_eq!(doc.signer, doc.body.root.account);
    let history = org_history(&alice.node, &id("acme"), None).unwrap();
    let last = history.last().unwrap();
    assert!(
        last.changes
            .iter()
            .any(|change| change.contains("remove device")),
        "the history says which device left: {last:?}"
    );
}

#[tokio::test]
async fn the_devices_of_no_other_member_are_touched() {
    let (alice, _) = alice().await;
    device(&alice).await;
    let bob = joined_bob(&alice).await;
    let key = AccountKey::generate();
    let added = add_device(&bob.node, "Bob's phone", &key.public(), None)
        .await
        .unwrap();
    assert!(matches!(added[0].1, Added::Done(_)), "{added:?}");
    let bobs = listed(&alice, "bob");
    assert_eq!(bobs.len(), 1);

    reset_member_devices(&alice.node, &id("acme"), &id("alice")).unwrap();

    assert_eq!(listed(&alice, "bob"), bobs);
    assert!(!current(&alice).body.revoked.contains(&key.public()));
}

#[tokio::test]
async fn a_reset_is_refused_for_each_state_it_cannot_take_and_signs_nothing() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let before = version(&alice);
    let signed = alice.root_keys.signed();

    let none = reset_member_devices(&alice.node, &id("acme"), &id("alice")).unwrap_err();
    assert_eq!(none.kind, ErrorKind::Conflict, "{none:?}");
    assert!(
        none.message.contains("first device with their account key"),
        "{none:?}"
    );
    let unknown = reset_member_devices(&alice.node, &id("acme"), &id("nobody")).unwrap_err();
    assert_eq!(unknown.kind, ErrorKind::NotFound, "{unknown:?}");
    let not_root = reset_member_devices(&bob.node, &id("acme"), &id("bob")).unwrap_err();
    assert_eq!(not_root.kind, ErrorKind::Forbidden, "{not_root:?}");
    let listing = devices_to_reset(&bob.node, &id("acme"), &id("bob")).unwrap_err();
    assert_eq!(listing.kind, ErrorKind::Forbidden, "{listing:?}");

    assert_eq!(alice.root_keys.signed(), signed, "nothing was signed");
    assert_eq!(version(&alice), before, "no version was written");
}

#[tokio::test]
async fn a_hosted_member_is_not_reset_and_the_way_back_is_named() {
    let (alice, _) = with_guest().await;
    let before = version(&alice);

    let error = reset_member_devices(&alice.node, &id("acme"), &id("carol")).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert!(
        error.message.contains("guest-remove --to-seat"),
        "{error:?}"
    );
    assert_eq!(version(&alice), before);
    assert_eq!(
        listed(&alice, "carol").len(),
        1,
        "the member keeps its device"
    );
}

/// Runs the flow of `agency device-reset` on alice's node for alice, and gives what it said, whether it asked, and the
/// answer.
fn flow(
    alice: &Running,
    is_asking: bool,
    answer: bool,
) -> (
    agency_core::Result<Option<agency_proto::org::SignedOrg>>,
    Vec<String>,
    bool,
) {
    let mut said = vec![];
    let mut asked = false;
    let done = agency_node::device_reset_flow::reset(
        &alice.node,
        &id("acme"),
        &id("alice"),
        is_asking,
        || {
            asked = true;
            answer
        },
        |line| said.push(line),
    );
    (done, said, asked)
}

#[tokio::test]
async fn the_flow_lists_each_device_then_asks_and_signs_only_after_a_yes() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    let before = version(&alice);

    let (done, said, asked) = flow(&alice, true, false);

    assert!(asked, "it asks");
    assert_eq!(done.unwrap(), None, "a no signs nothing");
    assert_eq!(version(&alice), before);
    assert!(
        said[0].contains("lists 1 device(s)") && said[0].contains("can never sign again"),
        "{said:?}"
    );
    assert!(
        said[1].contains(&key.public().pairing_code()) && said[1].contains("Test"),
        "{said:?}"
    );
    assert_eq!(said.last().unwrap(), "Nothing was removed.");

    let (done, said, asked) = flow(&alice, true, true);

    assert!(asked);
    assert_eq!(done.unwrap().unwrap().body.version, before + 1);
    assert!(
        said.last().unwrap().contains("agency device-add"),
        "{said:?}"
    );
}

#[tokio::test]
async fn the_flow_with_yes_does_not_ask_and_a_refusal_comes_before_anything_is_said() {
    let (alice, _) = alice().await;
    let (refused, said, asked) = flow(&alice, false, false);
    assert!(refused.is_err(), "alice lists no device yet");
    assert!(said.is_empty() && !asked, "{said:?}");
    device(&alice).await;
    let before = version(&alice);

    let (done, _, asked) = flow(&alice, false, false);

    assert!(!asked, "--yes does not ask");
    assert_eq!(done.unwrap().unwrap().body.version, before + 1);
}

#[tokio::test]
async fn the_listing_prints_a_label_made_printable() {
    let (alice, _) = alice().await;
    let key = AccountKey::generate();
    // A label a version signed before the hidden characters were refused may still hold: the root signs that version
    // here as it was, and the store keeps it as it keeps any version.
    let device = agency_proto::Device::new(
        key.public().device_id(),
        "Phone\u{202e}gnp.exe".into(),
        key.public(),
        agency_proto::Timestamp::parse(&alice.node.now_text()).unwrap(),
    );
    let before = current(&alice);
    let mut body = agency_proto::org::OrgDefinition::successor_of(&before, alice.node.now_text());
    body.people[0].devices.push(device);
    let root = body.root.public_key.clone();
    let signed = agency_proto::Signed::sign_with(Kind::Org, body, id("alice"), |text| {
        alice.root_keys.sign(&id("acme"), &root, text, "test")
    })
    .unwrap()
    .unwrap();
    alice.node.store().save_org(&signed).unwrap();

    let listed = devices_to_reset(&alice.node, &id("acme"), &id("alice")).unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(
        listed[0].label, "Phone?gnp.exe",
        "the reordering character does not reach the terminal"
    );
}
