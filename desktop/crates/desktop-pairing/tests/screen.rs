//! The screen where this app asks to be added, without its window: the name asked under, the request, the wait, and why a
//! request did not go. The app counts itself added only when the node lists its key, a name the node would refuse asks
//! nothing, and a failure to read the list leaves the screen as it was.
use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{
    AskedFor, Awaited, DeviceKey, DeviceNode, HeldKey, KeyBook, KeyScope, KeyStore, ListedOrg,
    Listing, NodeFailure, Outcome, ProviderFacts, ProviderKind, RawKey, SignRequest, StoreFailure,
    make_device_key,
};
use desktop_pairing::{Failure, MOST_NAME_CHARACTERS, NameProblem, Screen, name_problem};
use p256::ecdsa::SigningKey;
use std::collections::BTreeSet;

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", Id::parse("alice").unwrap())
}

fn public_of(byte: u8) -> PublicKey {
    let key = SigningKey::from_slice(&[byte; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

/// The orgs awaited when `org` did not take the device of key 1.
fn refused_by(org: &str) -> Awaited {
    Awaited::RefusedBy {
        org: Id::parse(org).unwrap(),
        signing: public_of(1).device_id(),
    }
}

struct Raw;

impl RawKey for Raw {
    fn sign_raw(&mut self, _: &SignRequest) -> Outcome {
        Outcome::Failed
    }
}

/// A key store that makes the test key `byte`, as the platform's would.
struct Store(u8);

impl KeyStore for Store {
    type Key = Raw;

    fn open(&mut self, _: &str) -> Result<HeldKey<Raw>, StoreFailure> {
        Err(StoreFailure::Missing)
    }

    fn create(&mut self, _: &str) -> Result<HeldKey<Raw>, StoreFailure> {
        Ok(HeldKey {
            key: Raw,
            public: public_of(self.0),
            facts: ProviderFacts {
                provider: ProviderKind::Hardware,
                is_exportable: false,
                is_archivable: false,
                asks_presence_each_use: true,
            },
        })
    }

    fn delete(&mut self, _: &str) {}
}

fn key(byte: u8) -> DeviceKey<Raw> {
    make_device_key(&mut Store(byte), &KeyBook::default(), &scope())
        .map(|(_, key)| key)
        .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"))
}

/// A node that answers the request as set, lists the keys it lists, and keeps what it was asked.
struct Node {
    asked: Vec<DeviceRequestInput>,
    ask_failure: Option<NodeFailure>,
    listed: Result<Vec<PublicKey>, NodeFailure>,
    /// The keys of the requests the node holds open: those it was asked for, until the test says otherwise.
    open: Vec<PublicKey>,
    scope: KeyScope,
}

impl Node {
    fn new() -> Self {
        Self {
            asked: Vec::new(),
            ask_failure: None,
            listed: Ok(Vec::new()),
            open: Vec::new(),
            scope: scope(),
        }
    }
}

impl DeviceNode for Node {
    fn scope(&self) -> &KeyScope {
        &self.scope
    }

    fn ask(&mut self, input: &DeviceRequestInput) -> Result<AskedFor, NodeFailure> {
        self.asked.push(input.clone());
        match self.ask_failure {
            Some(failure) => Err(failure),
            None => {
                self.open.push(input.public_key.clone());
                Ok(AskedFor {
                    public_key: input.public_key.clone(),
                    device_id: input.public_key.device_id(),
                })
            }
        }
    }

    fn devices(&mut self) -> Result<Listing, NodeFailure> {
        self.listed.clone().map(|keys| Listing {
            orgs: vec![ListedOrg {
                org: Id::parse("acme").unwrap(),
                keys,
                labels: Vec::new(),
            }],
            node_command: None,
            requests: Some(self.open.clone()),
        })
    }
}

const NAME: &str = "Agency on Windows";

#[test]
fn the_screen_starts_not_added_with_the_name_it_is_given_and_nothing_wrong() {
    assert_eq!(
        Screen::start(NAME),
        Screen::NotAdded {
            name: NAME.to_owned(),
            problem: None,
            failure: None,
        }
    );
    assert_eq!(Screen::start(NAME).code(), None);
}

#[test]
fn a_name_the_node_would_refuse_asks_nothing_and_says_which_problem_it_is() {
    let too_long = "a".repeat(MOST_NAME_CHARACTERS + 1);
    for (name, problem) in [
        ("", NameProblem::Empty),
        ("   ", NameProblem::Empty),
        ("a\u{7}b", NameProblem::Empty),
        ("a\u{202e}b", NameProblem::Empty),
        (too_long.as_str(), NameProblem::TooLong),
    ] {
        let mut node = Node::new();
        let screen = Screen::start(NAME).ask(&mut node, &key(1), name);
        assert!(node.asked.is_empty(), "{name:?} asks nothing");
        assert_eq!(
            screen,
            Screen::NotAdded {
                name: name.to_owned(),
                problem: Some(problem),
                failure: None,
            },
            "{name:?}"
        );
    }
    assert_eq!(name_problem(&"a".repeat(MOST_NAME_CHARACTERS)), None);
    assert_eq!(name_problem("Windows の Agency"), None);
}

#[test]
fn the_request_carries_the_trimmed_name_and_the_key_it_is_for_and_then_the_screen_waits_with_the_keys_own_code()
 {
    let mut node = Node::new();
    let key = key(1);
    let screen = Screen::start(NAME).ask(&mut node, &key, "  Desk app  ");
    assert_eq!(node.asked.len(), 1);
    assert_eq!(node.asked[0].label, "Desk app");
    assert_eq!(node.asked[0].public_key, public_of(1));
    assert!(matches!(screen, Screen::Waiting { .. }));
    assert_eq!(screen.code(), Some(public_of(1).pairing_code()));
}

#[test]
fn each_way_the_request_does_not_go_is_said_and_the_name_is_kept() {
    for (node_failure, failure) in [
        (NodeFailure::Unreachable, Failure::Unreachable),
        (NodeFailure::SignInGone, Failure::SignedOut),
        (NodeFailure::Refused, Failure::Refused),
        (NodeFailure::KeyRevoked, Failure::KeyRemoved),
        (NodeFailure::Other, Failure::NotAsked),
    ] {
        let mut node = Node::new();
        node.ask_failure = Some(node_failure);
        let screen = Screen::start(NAME).ask(&mut node, &key(1), "Desk app");
        assert_eq!(
            screen,
            Screen::NotAdded {
                name: "Desk app".to_owned(),
                problem: None,
                failure: Some(failure),
            },
            "{node_failure:?}"
        );
    }
}

#[test]
fn a_node_of_another_pair_is_not_asked_and_says_it_was_not_asked() {
    let mut node = Node::new();
    node.scope = KeyScope::new("https://other.example", Id::parse("alice").unwrap());
    let screen = Screen::start(NAME).ask(&mut node, &key(1), "Desk app");
    assert!(node.asked.is_empty());
    assert_eq!(
        screen,
        Screen::NotAdded {
            name: "Desk app".to_owned(),
            problem: None,
            failure: Some(Failure::NotAsked),
        }
    );
}

#[test]
fn the_app_is_added_only_when_the_node_lists_its_own_key() {
    let mut node = Node::new();
    let key = key(1);
    let waiting = Screen::start(NAME).ask(&mut node, &key, "Desk app");
    // Nothing listed, then another key listed: still waiting, and the code is the same.
    assert!(matches!(waiting.read(&mut node), Screen::Waiting { .. }));
    node.listed = Ok(vec![public_of(2)]);
    let still = waiting.read(&mut node);
    assert!(matches!(still, Screen::Waiting { .. }));
    assert_eq!(still.code(), waiting.code());
    node.listed = Ok(vec![public_of(2), public_of(1)]);
    let Screen::Added { device_id, listing } = waiting.read(&mut node) else {
        panic!("the node lists the key");
    };
    assert_eq!(device_id, public_of(1).device_id().to_string());
    assert_eq!(listing.orgs[0].keys, [public_of(2), public_of(1)]);
}

#[test]
fn a_waiting_screen_is_added_by_the_org_it_waits_for_and_no_other_screen_waits_for_one() {
    let mut node = Node::new();
    let waiting = Screen::start(NAME).ask(&mut node, &key(1), "Desk app");
    // The node lists the key in acme.
    node.listed = Ok(vec![public_of(1)]);
    let elsewhere = waiting.clone().awaiting(&refused_by("lab"));
    assert!(matches!(elsewhere.read(&mut node), Screen::Waiting { .. }));
    let added = waiting.awaiting(&refused_by("acme")).read(&mut node);
    assert!(matches!(added, Screen::Added { .. }));
    for screen in [Screen::start(NAME), added] {
        assert_eq!(screen.clone().awaiting(&refused_by("lab")), screen);
    }
}

#[test]
fn only_a_waiting_screen_has_a_list_and_an_old_key() {
    let mut node = Node::new();
    node.listed = Ok(vec![public_of(2)]);
    let signing = public_of(2).device_id();
    let replacing = Awaited::Replacing {
        signing: signing.clone(),
    };
    let start = Screen::start(NAME);
    let waiting = start
        .ask(&mut node, &key(1), "Desk app")
        .awaiting(&replacing);
    let listed = waiting.listing().expect("the list read with the request");
    assert_eq!(listed.orgs[0].keys, [public_of(2)]);
    let acme = BTreeSet::from([Id::parse("acme").unwrap()]);
    assert_eq!(waiting.old_key(), Some((signing, acme)));
    node.listed = Ok(vec![public_of(2), public_of(1)]);
    let added = waiting.read(&mut node);
    assert!(matches!(added, Screen::Added { .. }));
    for screen in [start, added] {
        assert!(screen.listing().is_none() && screen.old_key().is_none());
    }
}

#[test]
fn only_a_waiting_screen_names_the_orgs_it_waits_for() {
    let mut node = Node::new();
    let asked = Screen::start(NAME).ask(&mut node, &key(1), "Desk app");
    let waiting = asked.awaiting(&refused_by("lab")).read(&mut node);
    assert_eq!(waiting.awaited_orgs(), [Id::parse("lab").unwrap()]);
    node.open.clear();
    let ended = waiting.read(&mut node);
    assert!(matches!(ended, Screen::Ended { .. }));
    assert!(ended.awaited_orgs().is_empty());
    assert!(Screen::start(NAME).awaited_orgs().is_empty());
}

#[test]
fn a_request_that_ended_keeps_the_list_and_the_old_key_and_shows_no_code() {
    let mut node = Node::new();
    node.listed = Ok(vec![public_of(2)]);
    let signing = public_of(2).device_id();
    let waiting = Screen::start(NAME)
        .ask(&mut node, &key(1), "Desk app")
        .awaiting(&Awaited::Replacing {
            signing: signing.clone(),
        });
    node.open.clear();
    let ended = waiting.read(&mut node);
    assert!(matches!(ended, Screen::Ended { .. }));
    let acme = BTreeSet::from([Id::parse("acme").unwrap()]);
    assert_eq!(ended.old_key(), Some((signing, acme)));
    assert_eq!(ended.listing().unwrap().orgs[0].keys, [public_of(2)]);
    assert_eq!((ended.code(), ended.approval()), (None, None));
    // The orgs awaited may change after it ended, and with them the old key; it stays ended.
    let elsewhere = ended.clone().awaiting(&Awaited::AnyOrg);
    assert!(matches!(elsewhere, Screen::Ended { .. }));
    assert_eq!(elsewhere.old_key(), None);
}

#[test]
fn a_request_that_ended_is_read_on_and_added_once_the_node_lists_the_key_after_all() {
    let mut node = Node::new();
    let waiting = Screen::start(NAME).ask(&mut node, &key(1), "Desk app");
    node.open.clear();
    let ended = waiting.read(&mut node);
    assert_eq!(ended.read(&mut node), ended);
    node.listed = Err(NodeFailure::Unreachable);
    assert_eq!(ended.read(&mut node), ended);
    node.listed = Ok(vec![public_of(1)]);
    assert!(matches!(ended.read(&mut node), Screen::Added { .. }));
    assert_eq!(node.asked.len(), 1);
}

#[test]
fn a_request_that_ended_is_asked_again_with_the_same_key_and_the_answer_is_what_shows() {
    let mut node = Node::new();
    let key = key(1);
    let waiting = Screen::start(NAME).ask(&mut node, &key, NAME);
    node.open.clear();
    let ended = waiting.read(&mut node);
    let again = Screen::start(NAME).ask(&mut node, &key, NAME);
    assert_eq!(node.asked[1], node.asked[0]);
    assert_eq!(again.code(), waiting.code());
    assert_eq!(ended.clone().after_asking(again.clone()), again);
    // A try that did not go is said: there is no request left to wait for.
    for failure in every_failure() {
        let answer = Screen::not_asked(NAME, failure);
        assert_eq!(ended.clone().after_asking(answer.clone()), answer);
    }
}

#[test]
fn a_list_that_cannot_be_read_leaves_the_screen_as_it_was() {
    let mut node = Node::new();
    let waiting = Screen::start(NAME).ask(&mut node, &key(1), "Desk app");
    for failure in [
        NodeFailure::Unreachable,
        NodeFailure::SignInGone,
        NodeFailure::Other,
    ] {
        node.listed = Err(failure);
        assert_eq!(waiting.read(&mut node), waiting, "{failure:?}");
    }
}

#[test]
fn a_request_asked_again_goes_on_waiting_unless_its_key_can_never_be_added() {
    let mut node = Node::new();
    let waiting = Screen::start(NAME).ask(&mut node, &key(1), NAME);
    for failure in every_failure() {
        let answer = Screen::not_asked(NAME, failure);
        let expected = if failure.offers_new_key() {
            &answer
        } else {
            &waiting
        };
        assert_eq!(
            waiting.clone().after_asking(answer.clone()),
            *expected,
            "{failure:?}"
        );
        assert_eq!(Screen::start(NAME).after_asking(answer.clone()), answer);
    }
    assert_eq!(waiting.clone().after_asking(Screen::start(NAME)), waiting);
    let elsewhere = waiting.clone().awaiting(&refused_by("lab"));
    assert_eq!(waiting.after_asking(elsewhere.clone()), elsewhere);
}

#[test]
fn only_a_screen_not_added_asks_and_only_one_waiting_reads() {
    let mut node = Node::new();
    let key = key(1);
    let waiting = Screen::start(NAME).ask(&mut node, &key, "Desk app");
    assert_eq!(waiting.ask(&mut node, &key, "Another"), waiting);
    assert_eq!(node.asked.len(), 1, "a waiting request is not asked again");
    let not_added = Screen::start(NAME);
    assert_eq!(not_added.read(&mut node), not_added);
    node.listed = Ok(vec![public_of(1)]);
    let added = waiting.read(&mut node);
    assert_eq!(added.read(&mut node), added);
    assert_eq!(added.ask(&mut node, &key, "Another"), added);
    assert_eq!(node.asked.len(), 1);
}

#[test]
fn a_waiting_screen_says_where_to_approve_and_the_others_say_nothing() {
    let mut node = Node::new();
    let key = key(1);
    assert_eq!(Screen::start(NAME).approval(), None);
    let waiting = Screen::start(NAME).ask(&mut node, &key, "Desk app");
    let approval = waiting
        .approval()
        .expect("the list was read with the request");
    assert_eq!(approval.orgs.len(), 1);
    assert_eq!(approval.orgs[0].org, Id::parse("acme").unwrap());
    node.listed = Ok(vec![public_of(1)]);
    let added = waiting.read(&mut node);
    assert_eq!(
        added.approval(),
        None,
        "an added app has nothing to approve"
    );
}

#[test]
fn a_press_that_asks_nothing_is_told_before_any_key_is_wanted() {
    // A name that is no problem asks: a key is wanted.
    assert_eq!(Screen::start(NAME).unasked(NAME), None);
    // A name the node would refuse asks nothing, and says which problem it is.
    assert_eq!(
        Screen::start(NAME).unasked(""),
        Some(Screen::NotAdded {
            name: String::new(),
            problem: Some(NameProblem::Empty),
            failure: None,
        })
    );
    // A screen that waits or is added asks nothing again, whatever the name.
    let mut node = Node::new();
    let waiting = Screen::start(NAME).ask(&mut node, &key(1), NAME);
    assert!(matches!(waiting, Screen::Waiting { .. }));
    assert_eq!(waiting.unasked(NAME), Some(waiting.clone()));
}

#[test]
fn a_failure_of_the_app_before_the_request_keeps_the_name_and_asks_nothing() {
    assert_eq!(
        Screen::not_asked(NAME, Failure::SignedOut),
        Screen::NotAdded {
            name: NAME.to_owned(),
            problem: None,
            failure: Some(Failure::SignedOut),
        }
    );
}

/// Every failure the screen can say, each once: a new variant has to be added here, and so has to say whether it offers a key.
fn every_failure() -> Vec<Failure> {
    use desktop_decide::{NotStarted, Refusal, Unavailable};
    let refusals = [
        Refusal::NotHardware,
        Refusal::NotGeneratedInProvider,
        Refusal::Exportable,
        Refusal::Archivable,
        Refusal::NoPresencePolicy,
    ];
    let unavailable = [
        Unavailable::NothingKept,
        Unavailable::Gone,
        Unavailable::Changed,
        Unavailable::AlreadyKept,
        Unavailable::NameTaken,
        Unavailable::Failed,
    ]
    .into_iter()
    .chain(refusals.map(Unavailable::Refused));
    let not_started = [
        NotStarted::BookUnread,
        NotStarted::BookChanged,
        NotStarted::BookNotWritten,
        NotStarted::BookNotConfirmed,
    ]
    .into_iter()
    .chain(unavailable.map(NotStarted::Key));
    [
        Failure::Unreachable,
        Failure::SignedOut,
        Failure::Refused,
        Failure::KeyRemoved,
        Failure::NotAsked,
        Failure::PairInUse,
    ]
    .into_iter()
    .chain(not_started.map(Failure::KeysNotStarted))
    .collect()
}

#[test]
fn a_new_key_is_offered_only_for_a_key_removed_gone_or_refused() {
    use desktop_decide::{NotStarted, Unavailable};
    for failure in every_failure() {
        let is_lost = matches!(
            failure,
            Failure::KeyRemoved
                | Failure::KeysNotStarted(NotStarted::Key(
                    Unavailable::Gone | Unavailable::Refused(_)
                ))
        );
        assert_eq!(failure.offers_new_key(), is_lost, "{failure:?}");
    }
    // A key that answers with another public key is not the app's: nothing is made beside it.
    assert!(!Failure::KeysNotStarted(NotStarted::Key(Unavailable::Changed)).offers_new_key());
    assert!(!Failure::PairInUse.offers_new_key());
}
