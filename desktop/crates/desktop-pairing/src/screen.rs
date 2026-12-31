//! What the screen where this app asks to be added shows, without the window: the name asked under, each stage of
//! the request, and why a request did not go. The window draws what this says and does nothing of its own, so the
//! rules of the screen are the ones checked here.
//!
//! The request is made for one key and one pair of home node and account (`Pairing`), and the screen counts the app
//! added only when the node lists that key. Nothing is asked for a name the node would refuse, and a failure to read the
//! node's list leaves the screen as it was.
use agency_proto::Id;
use agency_proto::org::label_ok_to_write;
use desktop_decide::{
    Approval, Awaited, DeviceKey, DeviceNode, Listing, NodeFailure, NotPaired, NotStarted, Pairing,
    PairingStage, RawKey, Unavailable,
};
use std::collections::BTreeSet;

/// Why the name cannot be asked under: a person is told what to change, and nothing is asked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameProblem {
    Empty,
    TooLong,
}

/// The longest name a device may have, in characters (the protocol's rule for a device's label).
pub const MOST_NAME_CHARACTERS: usize = 80;

/// What is wrong with `name` as the name of this app, if anything. A name the node would not write is a problem even when
/// it is neither empty nor too long (a control or hidden character): the screen says it as an empty one, since it has no
/// words for a character the person cannot see.
pub fn name_problem(name: &str) -> Option<NameProblem> {
    let name = name.trim();
    if name.chars().count() > MOST_NAME_CHARACTERS {
        return Some(NameProblem::TooLong);
    }
    if label_ok_to_write(name) {
        None
    } else {
        Some(NameProblem::Empty)
    }
}

/// Why a request did not go, in the three ways the screen says apart and the one it says as the web does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The node did not answer: nothing was requested.
    Unreachable,
    /// The sign-in is gone: sign in again, then add the app.
    SignedOut,
    /// The node answered and did not take the request.
    Refused,
    /// An org of the account removed a device with this key: the key is never added again, and the app makes a new one
    /// when the person asks (a step of its own).
    KeyRemoved,
    /// Anything else: the node's answer was not one for this key, or could not be read.
    NotAsked,
    /// The app's key was not opened or made, so nothing was asked: what the key start says of why.
    KeysNotStarted(NotStarted),
    /// Something else in this app holds the pair's key (an earlier page still finishing a step), so the key was neither opened
    /// nor made and nothing was asked. It is let go when that ends, and the next press starts again.
    PairInUse,
}

impl Failure {
    /// Whether the person is offered a new key for the pair: when the node removed the key, and when the key the app keeps is
    /// gone from the platform or refused there. Each is a key that can never sign for the pair again, and only the person's
    /// press makes the new one, which is a new device to add. A key that answers with another public key than the one kept is
    /// not among them: what holds its name is not the app's key, and the app makes nothing beside it.
    #[must_use]
    pub const fn offers_new_key(self) -> bool {
        matches!(
            self,
            Self::KeyRemoved
                | Self::KeysNotStarted(NotStarted::Key(
                    Unavailable::Gone | Unavailable::Refused(_)
                ))
        )
    }
}

/// Where the screen stands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Screen {
    /// Not added: the name the person may change, and why the last try did not go, if one did not.
    NotAdded {
        name: String,
        problem: Option<NameProblem>,
        failure: Option<Failure>,
    },
    /// Asked, and no device of the account is this key yet: the code the person compares on the approving device.
    Waiting { pairing: Box<Pairing> },
    /// The node no longer holds the request open and the app is not added: the person is offered to ask again, with the same
    /// key and so with the same code. The list is still read, since an approval taken before can add the app yet.
    Ended { pairing: Box<Pairing> },
    /// The node lists this key as a device of the account, in `listing`, the list that said so.
    Added { device_id: String, listing: Listing },
}

fn failure_of(not_paired: NotPaired) -> Failure {
    match not_paired {
        NotPaired::Node(NodeFailure::Unreachable) => Failure::Unreachable,
        NotPaired::Node(NodeFailure::SignInGone) => Failure::SignedOut,
        NotPaired::Node(NodeFailure::Refused) => Failure::Refused,
        NotPaired::Node(NodeFailure::KeyRevoked) => Failure::KeyRemoved,
        NotPaired::Node(NodeFailure::Other)
        | NotPaired::WrongNode
        | NotPaired::AnswerForAnotherKey => Failure::NotAsked,
    }
}

impl Screen {
    /// Not added, with `name` in the field (the first name, or what the person wrote).
    pub fn start(name: &str) -> Self {
        Self::NotAdded {
            name: name.to_owned(),
            problem: None,
            failure: None,
        }
    }

    /// Where the request is approved, while it waits and once the node's list has been read: the orgs it waits for and
    /// the devices that can approve in each, and the command to approve on the node's machine (`Pairing::approval`).
    pub fn approval(&self) -> Option<Approval> {
        match self {
            Self::Waiting { pairing } => pairing.approval(),
            Self::NotAdded { .. } | Self::Ended { .. } | Self::Added { .. } => None,
        }
    }

    /// The node's list as it was last read, while a request waits and once it ended.
    pub fn listing(&self) -> Option<&Listing> {
        match self {
            Self::Waiting { pairing } | Self::Ended { pairing } => pairing.listing(),
            Self::NotAdded { .. } | Self::Added { .. } => None,
        }
    }

    /// The device of the old key that the app signs with until this one is added, and the orgs that list it (`Pairing::old_key`).
    pub fn old_key(&self) -> Option<(Id, BTreeSet<Id>)> {
        match self {
            Self::Waiting { pairing } | Self::Ended { pairing } => pairing.old_key(),
            Self::NotAdded { .. } | Self::Added { .. } => None,
        }
    }

    /// The orgs that the request still waits for (`Pairing::awaited_orgs`).
    pub fn awaited_orgs(&self) -> Vec<Id> {
        match self {
            Self::Waiting { pairing } => pairing.awaited_orgs(),
            Self::NotAdded { .. } | Self::Ended { .. } | Self::Added { .. } => Vec::new(),
        }
    }

    /// The code to compare, while the request waits.
    pub fn code(&self) -> Option<String> {
        match self {
            Self::Waiting { pairing } => Some(pairing.code()),
            Self::NotAdded { .. } | Self::Ended { .. } | Self::Added { .. } => None,
        }
    }

    /// What a press asks nothing of the key or the node leaves: the screen as it is when it is not one that asks, or the
    /// screen that says the name is a problem. `None` is a press that asks, so a key is wanted only then.
    pub fn unasked(&self, name: &str) -> Option<Self> {
        let Self::NotAdded { .. } = self else {
            return Some(self.clone());
        };
        name_problem(name).map(|problem| Self::NotAdded {
            name: name.to_owned(),
            problem: Some(problem),
            failure: None,
        })
    }

    /// The screen of a press that went no further than a failure of the app's own: nothing was asked, and the name is kept.
    pub fn not_asked(name: &str, failure: Failure) -> Self {
        Self::NotAdded {
            name: name.to_owned(),
            problem: None,
            failure: Some(failure),
        }
    }

    /// The person pressed the button with `name` in the field. A name that is a problem asks nothing; any other asks `node`
    /// to add `key`, and the screen waits for the node's list to hold it, or says why it did not go and keeps the name.
    pub fn ask<K: RawKey>(
        &self,
        node: &mut impl DeviceNode,
        key: &DeviceKey<K>,
        name: &str,
    ) -> Self {
        if let Some(unasked) = self.unasked(name) {
            return unasked;
        }
        match Pairing::ask(node, key, name.trim()) {
            Ok(pairing) => Self::Waiting {
                pairing: Box::new(pairing),
            },
            Err(not_paired) => Self::NotAdded {
                name: name.to_owned(),
                problem: None,
                failure: Some(failure_of(not_paired)),
            },
        }
    }

    /// The screen once a request it made is answered with `answer`. One that waits already asked again for the same key: a try
    /// that did not go leaves the request the node has, so it goes on waiting, unless the key can never be added.
    #[must_use]
    pub fn after_asking(self, answer: Self) -> Self {
        match (&self, &answer) {
            (Self::Waiting { .. }, Self::NotAdded { failure, .. })
                if !failure.is_some_and(Failure::offers_new_key) =>
            {
                self
            }
            _ => answer,
        }
    }

    /// The screen whose request is waited for in the orgs of `awaited`. One that waits for no request is as it was.
    #[must_use]
    pub fn awaiting(self, awaited: &Awaited) -> Self {
        let waited_for = |pairing: Box<Pairing>| Box::new(pairing.awaiting(awaited.clone()));
        match self {
            Self::Waiting { pairing } => Self::Waiting {
                pairing: waited_for(pairing),
            },
            Self::Ended { pairing } => Self::Ended {
                pairing: waited_for(pairing),
            },
            Self::NotAdded { .. } | Self::Added { .. } => self,
        }
    }

    /// The screen after reading the node's list: added when the awaited orgs list this key, waiting when they do not and the node
    /// holds the request open, ended when it says that it does not, and as it was when the list cannot be read.
    pub fn read(&self, node: &mut impl DeviceNode) -> Self {
        let pairing = match self {
            Self::Waiting { pairing } | Self::Ended { pairing } => pairing,
            Self::NotAdded { .. } | Self::Added { .. } => return self.clone(),
        };
        match pairing.checked(node) {
            Ok(checked) if checked.stage() == PairingStage::Added => Self::Added {
                device_id: checked.device_id().to_string(),
                listing: checked.listing().cloned().unwrap_or_default(),
            },
            Ok(checked) if checked.stage() == PairingStage::Ended => Self::Ended {
                pairing: Box::new(checked),
            },
            Ok(checked) => Self::Waiting {
                pairing: Box::new(checked),
            },
            Err(_) => self.clone(),
        }
    }
}
