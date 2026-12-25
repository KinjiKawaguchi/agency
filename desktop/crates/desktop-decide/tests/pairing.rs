//! P10 of #2138: pairing binds the request, the code and "added" to one key and one pair of home node and account. The
//! request carries the public key of the qualified key, the code is the key's own, and the app is added only when the
//! node's device list holds that exact public key: not a label, and not an answer to the request. An app that one org refused
//! is added only when that org lists the key, and a new key only when no org is left that lists the old key alone.
mod support;

use agency_proto::client::DeviceRequestInput;
use agency_proto::{Custody, Id, PublicKey};
use desktop_decide::{
    ApprovalOrg, AskedFor, Awaited, DeviceKey, DeviceNode, KeyBook, KeyRecord, KeyScope, ListedOrg,
    Listing, NodeFailure, NotPaired, Pairing, PairingStage, device_request, make_device_key,
    open_device_key,
};
use proptest::prelude::*;
use support::{FakeStore, GOOD_FACTS, id, public, signing_key};

fn scope(node: &str) -> KeyScope {
    KeyScope::new(node, id("alice"))
}

fn here() -> KeyScope {
    scope("https://node.example")
}

fn elsewhere() -> KeyScope {
    scope("https://other.example")
}

/// The app's key `byte` for `scope`, opened as the app opens a kept key.
fn device_key(scope: &KeyScope, byte: u8) -> DeviceKey<support::RecordingProvider> {
    let reference = scope.reference();
    let mut store = FakeStore::new().with_key(&reference, byte, GOOD_FACTS);
    let record = KeyRecord::loaded(reference, public(&signing_key(byte)), true);
    let book = KeyBook::default().with_new(scope.clone(), record).unwrap();
    open_device_key(&mut store, &book, scope).expect("a key that qualifies opens")
}

/// What the node answers to a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    AsAsked,
    /// The request of another key.
    AnotherKey,
    /// The request of another key, under the device id of the key asked for.
    AnotherKeyRightId,
    /// The right key under another device id.
    AnotherDeviceId,
}

/// A node for one signed-in account: what it lists, what it was asked, and how it answers.
struct FakeNode {
    scope: KeyScope,
    orgs: Vec<ListedOrg>,
    asked: Vec<DeviceRequestInput>,
    answer: Answer,
    failure: Option<NodeFailure>,
    /// The list alone cannot be read; a request is still taken.
    list_failure: Option<NodeFailure>,
    command: Option<String>,
    /// The keys of the requests the node holds open; None when it does not say.
    requests: Option<Vec<PublicKey>>,
}

impl FakeNode {
    fn new(scope: KeyScope) -> Self {
        Self {
            scope,
            orgs: Vec::new(),
            asked: Vec::new(),
            answer: Answer::AsAsked,
            failure: None,
            list_failure: None,
            command: None,
            requests: Some(Vec::new()),
        }
    }

    /// The devices of `org` have these labels, and the node gives this command to its owner.
    fn labelled(mut self, org: &str, labels: &[&str]) -> Self {
        for listed in self.orgs.iter_mut().filter(|listed| listed.org == id(org)) {
            listed.labels = labels.iter().map(|label| (*label).to_owned()).collect();
        }
        self
    }

    /// The node lists these keys (the test keys `bytes`) under `org`.
    fn listing(mut self, org: &str, bytes: &[u8]) -> Self {
        self.orgs.push(ListedOrg {
            org: id(org),
            keys: bytes
                .iter()
                .map(|byte| public(&signing_key(*byte)))
                .collect(),
            labels: Vec::new(),
        });
        self
    }
}

impl DeviceNode for FakeNode {
    fn scope(&self) -> &KeyScope {
        &self.scope
    }

    fn ask(&mut self, input: &DeviceRequestInput) -> Result<AskedFor, NodeFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        self.asked.push(input.clone());
        let key: PublicKey = match self.answer {
            Answer::AnotherKey | Answer::AnotherKeyRightId => public(&signing_key(250)),
            _ => input.public_key.clone(),
        };
        let device_id: Id = match self.answer {
            Answer::AnotherDeviceId => id("d-000000000000"),
            Answer::AnotherKeyRightId => input.public_key.device_id(),
            _ => key.device_id(),
        };
        Ok(AskedFor {
            public_key: key,
            device_id,
        })
    }

    fn devices(&mut self) -> Result<Listing, NodeFailure> {
        match self.failure.or(self.list_failure) {
            Some(failure) => Err(failure),
            None => Ok(Listing {
                orgs: self.orgs.clone(),
                node_command: self.command.clone(),
                requests: self.requests.clone(),
            }),
        }
    }
}

fn waiting(node: &mut FakeNode, byte: u8) -> Pairing {
    Pairing::ask(node, &device_key(&here(), byte), "Work laptop")
        .expect("a node that answers for the key takes the request")
}

#[test]
fn the_request_carries_the_public_key_of_the_key_with_the_custody_only_a_qualified_key_asks() {
    let key = device_key(&here(), 7);
    let input = device_request(&key, "Work laptop");
    assert_eq!(input.label, "Work laptop");
    assert_eq!(input.public_key, public(&signing_key(7)));
    assert_eq!(input.custody, Some(Custody::Hardware));
    let mut node = FakeNode::new(here());
    waiting(&mut node, 7);
    assert_eq!(node.asked, vec![input], "that request is what the node got");
}

#[test]
fn a_request_the_node_took_is_waiting_and_not_added() {
    let mut node = FakeNode::new(here());
    let pairing = waiting(&mut node, 7);
    assert_eq!(pairing.stage(), PairingStage::Waiting);
    assert_eq!(
        pairing.checked(&mut node).unwrap().stage(),
        PairingStage::Waiting,
        "the node holds the request and lists no such device"
    );
}

#[test]
fn the_code_is_computed_from_the_key() {
    let key = device_key(&here(), 7);
    let mut node = FakeNode::new(here());
    let pairing = Pairing::ask(&mut node, &key, "Work laptop").unwrap();
    assert_eq!(pairing.code(), key.public().pairing_code());
    assert_ne!(
        pairing.code(),
        device_key(&here(), 8).public().pairing_code()
    );
}

#[test]
fn an_answer_for_another_key_or_another_device_id_is_not_a_waiting_request() {
    for answer in [
        Answer::AnotherKey,
        Answer::AnotherKeyRightId,
        Answer::AnotherDeviceId,
    ] {
        let mut node = FakeNode::new(here());
        node.answer = answer;
        let result = Pairing::ask(&mut node, &device_key(&here(), 7), "Work laptop");
        assert_eq!(
            result.err(),
            Some(NotPaired::AnswerForAnotherKey),
            "{answer:?}"
        );
    }
}

#[test]
fn a_node_that_cannot_be_asked_leaves_no_pairing_and_says_why() {
    for failure in [
        NodeFailure::Unreachable,
        NodeFailure::Refused,
        NodeFailure::Other,
    ] {
        let mut node = FakeNode::new(here());
        node.failure = Some(failure);
        let result = Pairing::ask(&mut node, &device_key(&here(), 7), "Work laptop");
        assert_eq!(result.err(), Some(NotPaired::Node(failure)));
    }
}

#[test]
fn the_list_that_holds_the_key_adds_it_in_any_org_and_beside_other_devices() {
    let lists: [Vec<(&str, Vec<u8>)>; 3] = [
        vec![("acme", vec![7])],
        vec![("acme", vec![3, 7])],
        vec![("acme", vec![3]), ("other", vec![7])],
    ];
    for orgs in lists {
        let mut node = FakeNode::new(here());
        let pairing = waiting(&mut node, 7);
        for (org, bytes) in orgs {
            node = node.listing(org, &bytes);
        }
        assert_eq!(
            pairing.checked(&mut node).unwrap().stage(),
            PairingStage::Added
        );
    }
}

#[test]
fn a_list_that_holds_only_other_keys_does_not_add_it() {
    let mut node = FakeNode::new(here());
    let pairing = waiting(&mut node, 7);
    node = node.listing("acme", &[8, 3]).listing("other", &[9]);
    assert_eq!(
        pairing.checked(&mut node).unwrap().stage(),
        PairingStage::Waiting
    );
}

#[test]
fn a_pairing_belongs_to_the_pair_it_was_asked_under() {
    let mut node = FakeNode::new(here());
    let pairing = waiting(&mut node, 7);
    // Another home node, whose list holds this very key.
    let mut other = FakeNode::new(elsewhere()).listing("acme", &[7]);
    assert_eq!(
        pairing.checked(&mut other).err(),
        Some(NotPaired::WrongNode)
    );
    // And no request is made at a node that is not the pair of the key.
    let result = Pairing::ask(&mut other, &device_key(&here(), 7), "Work laptop");
    assert_eq!(result.err(), Some(NotPaired::WrongNode));
    assert!(
        other.asked.is_empty(),
        "nothing was asked of the other node"
    );
    assert_eq!(pairing.scope(), &here());
}

/// A key is for one pair of home node and account, and the key says which: the one the app opened for a pair is never
/// asked to be added at the node of another, whatever scope that node holds.
#[test]
fn a_key_of_one_pair_is_never_asked_for_under_another() {
    let key = device_key(&here(), 7);
    let mut node = FakeNode::new(elsewhere());
    assert_eq!(
        Pairing::ask(&mut node, &key, "Laptop").err(),
        Some(NotPaired::WrongNode)
    );
    assert!(node.asked.is_empty(), "no request left the app");
    assert_eq!(key.scope(), &here());
    let mut own = FakeNode::new(here());
    assert!(Pairing::ask(&mut own, &key, "Laptop").is_ok());
    assert_eq!(own.asked.len(), 1);
}

#[test]
fn a_key_made_for_a_pair_is_for_that_pair() {
    let (_, key) = make_device_key(&mut FakeStore::new(), &KeyBook::default(), &elsewhere())
        .expect("a key that qualifies is made");
    assert_eq!(key.scope(), &elsewhere());
    let mut node = FakeNode::new(here());
    assert_eq!(
        Pairing::ask(&mut node, &key, "Laptop").err(),
        Some(NotPaired::WrongNode)
    );
    let pairing = Pairing::ask(&mut FakeNode::new(elsewhere()), &key, "Laptop").unwrap();
    assert_eq!(pairing.scope(), &elsewhere());
}

#[test]
fn a_node_that_does_not_answer_leaves_the_pairing_as_it_was() {
    let mut node = FakeNode::new(here());
    let pairing = waiting(&mut node, 7);
    node.failure = Some(NodeFailure::Unreachable);
    assert_eq!(
        pairing.checked(&mut node).err(),
        Some(NotPaired::Node(NodeFailure::Unreachable))
    );
    assert_eq!(pairing.stage(), PairingStage::Waiting);
}

#[test]
fn a_key_that_the_list_no_longer_holds_is_not_added() {
    let mut node = FakeNode::new(here()).listing("acme", &[7]);
    let added = waiting(&mut node, 7).checked(&mut node).unwrap();
    assert_eq!(added.stage(), PairingStage::Added);
    let mut node = FakeNode::new(here()).listing("acme", &[3]);
    assert_eq!(
        added.checked(&mut node).unwrap().stage(),
        PairingStage::Waiting
    );
}

/// The test key that the app signs with while it asks again.
const IN_USE: u8 = 3;

/// The stage of a request for the key `own`, after acme refused the app that signs with `IN_USE`, once the node lists `orgs`.
fn stage_after_acme_refused(own: u8, orgs: &[(&str, Vec<u8>)]) -> PairingStage {
    let mut node = FakeNode::new(here());
    let pairing = waiting(&mut node, own).awaiting(Awaited::RefusedBy {
        org: id("acme"),
        signing: public(&signing_key(IN_USE)).device_id(),
    });
    for (org, bytes) in orgs {
        node = node.listing(org, bytes);
    }
    pairing.checked(&mut node).unwrap().stage()
}

#[test]
fn an_app_that_one_org_refused_is_added_only_once_that_org_lists_the_key() {
    use PairingStage::{Added, Waiting};
    for (orgs, stage) in [
        (vec![("acme", vec![]), ("lab", vec![IN_USE])], Waiting),
        (vec![("acme", vec![9]), ("lab", vec![IN_USE])], Waiting),
        (vec![("lab", vec![IN_USE])], Waiting),
        (vec![], Waiting),
        (vec![("acme", vec![IN_USE]), ("lab", vec![IN_USE])], Added),
        (vec![("acme", vec![9, IN_USE]), ("lab", vec![])], Added),
    ] {
        assert_eq!(stage_after_acme_refused(IN_USE, &orgs), stage, "{orgs:?}");
    }
}

#[test]
fn a_new_key_is_added_only_once_every_org_that_lists_the_old_one_lists_it_too() {
    use PairingStage::{Added, Waiting};
    for (orgs, stage) in [
        (vec![("acme", vec![7]), ("lab", vec![IN_USE])], Waiting),
        (vec![("acme", vec![]), ("lab", vec![IN_USE, 7])], Waiting),
        (vec![("acme", vec![7]), ("lab", vec![IN_USE, 7])], Added),
        (
            vec![
                ("acme", vec![7]),
                ("lab", vec![IN_USE, 7]),
                ("club", vec![9]),
            ],
            Added,
        ),
    ] {
        assert_eq!(stage_after_acme_refused(7, &orgs), stage, "{orgs:?}");
    }
}

proptest! {
    /// Handed over, the key signs for the org that refused the app and for every org the key in use signed for.
    #[test]
    fn an_app_asked_for_again_is_added_exactly_when_nothing_is_lost_by_its_key(
        own in prop::sample::select(vec![IN_USE, 7]),
        keys in prop::array::uniform3(prop::option::of(
            prop::sample::subsequence(vec![IN_USE, 7, 9], 0..=3),
        )),
    ) {
        let orgs: Vec<(&str, Vec<u8>)> = ["acme", "lab", "club"]
            .into_iter()
            .zip(keys)
            .filter_map(|(org, keys)| keys.map(|keys| (org, keys)))
            .collect();
        let signs_for = |byte: u8| -> Vec<&str> {
            orgs.iter()
                .filter(|(_, keys)| keys.contains(&byte))
                .map(|(org, _)| *org)
                .collect()
        };
        let (before, after) = (signs_for(IN_USE), signs_for(own));
        let expected = after.contains(&"acme") && before.iter().all(|org| after.contains(org));
        let is_added = stage_after_acme_refused(own, &orgs) == PairingStage::Added;
        prop_assert_eq!(is_added, expected);
    }

    #[test]
    fn added_exactly_when_the_list_holds_the_key(
        own in 1u8..=100,
        listed in prop::collection::vec((prop::sample::select(vec!["acme", "other"]), 1u8..=100), 0..6),
    ) {
        let mut node = FakeNode::new(here());
        let pairing = waiting(&mut node, own);
        for (org, byte) in &listed {
            node = node.listing(org, &[*byte]);
        }
        let expected = listed.iter().any(|(_, byte)| *byte == own);
        let stage = pairing.checked(&mut node).unwrap().stage();
        prop_assert_eq!(stage == PairingStage::Added, expected);
    }
}

/// Where the request is approved is what the node's list says, org by org: an org that already lists the key needs no
/// approval, and an org with no device of the account says so with no labels. It tells the person where to go and
/// decides nothing about "added".
#[test]
fn where_to_approve_is_the_orgs_that_do_not_list_the_key_with_the_labels_of_their_devices() {
    let mut node = FakeNode::new(here())
        .listing("acme", &[1, 2])
        .listing("lab", &[])
        .listing("club", &[7, 3]);
    node = node.labelled("acme", &["iPhone", "Mac"]);
    node.command = Some("agency device-add".to_owned());
    let pairing = waiting(&mut node, 7);
    let approval = pairing.approval().expect("a list that was read");
    assert_eq!(
        approval.orgs,
        vec![
            ApprovalOrg {
                org: id("acme"),
                devices: vec!["iPhone".to_owned(), "Mac".to_owned()]
            },
            ApprovalOrg {
                org: id("lab"),
                devices: vec![]
            },
        ],
        "the org that lists the key needs no approval"
    );
    assert_eq!(approval.command.as_deref(), Some("agency device-add"));
    assert_eq!(
        pairing.stage(),
        PairingStage::Waiting,
        "a listed key is added only by a later read"
    );
}

#[test]
fn a_list_that_cannot_be_read_says_nothing_of_where_to_approve_and_the_request_still_waits() {
    let mut node = FakeNode::new(here()).listing("acme", &[1]);
    node.list_failure = Some(NodeFailure::Unreachable);
    let pairing = waiting(&mut node, 7);
    assert_eq!(pairing.approval(), None);
    assert_eq!(pairing.stage(), PairingStage::Waiting);
    // A later read that works says it, and one that fails leaves what was said.
    node.list_failure = None;
    let read = pairing.checked(&mut node).unwrap();
    assert!(read.approval().is_some());
    node.list_failure = Some(NodeFailure::Other);
    assert!(read.checked(&mut node).is_err());
    assert!(read.approval().is_some());
}

#[test]
fn a_node_that_gives_no_command_gives_none_and_none_is_made_up() {
    let mut node = FakeNode::new(here()).listing("acme", &[1]);
    let pairing = waiting(&mut node, 7);
    assert_eq!(pairing.approval().unwrap().command, None);
}
