//! Pairing: the app, with the key it holds, asks its home node to be added as a device of the account, shows the
//! person the code to compare, waits, and counts itself added only when the node lists the key.
//!
//! P10 of #2138. Everything is bound to one key and one pair of home node and account: the request carries the public
//! key read from the qualified key, the code on screen is computed from that same key and never from what the node
//! answered, and "added" is the node's device list for the account holding that exact public key. A label is no
//! match, and neither is an answer to the request: a node that took the request has asked someone to approve it, and
//! that is waiting. Nothing is signed at pairing, because the request has no signature (`DeviceRequestInput` is the
//! label, the public key and the custody), so the key signs only what `qualify` and the deciding steps ask of it.
use crate::keys::KeyScope;
use crate::lifetime::DeviceKey;
use crate::provider::RawKey;
use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use std::collections::BTreeSet;

/// Why the node gave no answer: it could not be reached, the sign-in is gone, the node refused, an org of the account has
/// removed a device with this key (a removed device's key is never added again, so the app makes a new key), or anything
/// else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeFailure {
    Unreachable,
    SignInGone,
    KeyRevoked,
    Refused,
    Other,
}

/// What the node says it kept of a request: the key and the device id it would give the device. Nothing else of the
/// node's answer is read, so a field a newer node adds changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedFor {
    pub public_key: PublicKey,
    pub device_id: Id,
}

/// The devices one org lists for the account: their keys, which are what "added" is decided on, and the labels of the
/// devices, which only tell the person where to approve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedOrg {
    pub org: Id,
    pub keys: Vec<PublicKey>,
    pub labels: Vec<String>,
}

impl ListedOrg {
    fn lists_device(&self, device: &Id) -> bool {
        self.keys.iter().any(|key| key.device_id() == *device)
    }
}

/// The account's devices as the node lists them, by org, and the command the node gave its owner to approve on its machine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub orgs: Vec<ListedOrg>,
    pub node_command: Option<String>,
    /// The public keys of the requests to add a device that the node holds open for the account. None when the node's answer
    /// does not say, which is not "none is open".
    pub requests: Option<Vec<PublicKey>>,
}

impl Listing {
    /// The orgs that list `device`.
    pub fn orgs_with(&self, device: &Id) -> BTreeSet<Id> {
        self.orgs
            .iter()
            .filter(|org| org.lists_device(device))
            .map(|org| org.org.clone())
            .collect()
    }
}

/// An org where the request has still to be approved, and the labels of the devices of the account that can approve it
/// there: none, and it is approved on the node's machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalOrg {
    pub org: Id,
    pub devices: Vec<String>,
}

/// Where a person approves the request, as the node's list says it: the orgs that do not list the key yet, and the command
/// the node gave for approving on its machine, when it gave one. It tells the person what to do and decides nothing: "added"
/// is decided on the keys alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub orgs: Vec<ApprovalOrg>,
    pub command: Option<String>,
}

impl Approval {
    /// The orgs of `listing` that do not list `public`, with the labels of the devices each lists, and the node's command.
    fn of(listing: &Listing, public: &PublicKey) -> Self {
        Self {
            orgs: listing
                .orgs
                .iter()
                .filter(|org| !org.keys.contains(public))
                .map(|org| ApprovalOrg {
                    org: org.org.clone(),
                    devices: org.labels.clone(),
                })
                .collect(),
            command: listing.node_command.clone(),
        }
    }
}

/// The app's home node as one signed-in account sees it, and no other: the two routes of the Client API that pairing
/// uses (`POST /api/devices/requests` and `GET /api/devices`).
pub trait DeviceNode {
    /// The home node and account this client is signed in to.
    fn scope(&self) -> &KeyScope;
    /// Asks to add a device. The node keeps the request and answers it as it kept it.
    fn ask(&mut self, input: &DeviceRequestInput) -> Result<AskedFor, NodeFailure>;
    /// The account's devices, by org.
    fn devices(&mut self) -> Result<Listing, NodeFailure>;
}

/// Why the request was not made or the list not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPaired {
    /// The node gave no answer.
    Node(NodeFailure),
    /// The node is another home node or account than the one the key is for.
    WrongNode,
    /// The node answered a request for another key than the one the app asked for.
    AnswerForAnotherKey,
}

/// The orgs whose lists say that the app is added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Awaited {
    /// Any org of the account: the app signs with no key, so the first org that lists its key is one it can sign for.
    #[default]
    AnyOrg,
    /// The org `org`, which did not take the device `signing` that the app signs with. The app goes on signing as `signing` for
    /// the orgs that list it, so a key that takes its place has to be listed by those too before it does.
    RefusedBy { org: Id, signing: Id },
    /// Every org that lists the device `signing`, whose key the new one replaces: the app signs as `signing` for those until
    /// then, and no org in particular was asked for.
    Replacing { signing: Id },
}

impl Awaited {
    /// The device that the app signs with while it waits; none when it signs with no key.
    pub fn signing(&self) -> Option<&Id> {
        match self {
            Self::AnyOrg => None,
            Self::RefusedBy { signing, .. } | Self::Replacing { signing } => Some(signing),
        }
    }

    /// Whether the app signs for `listed` while it waits.
    fn signs_for(&self, listed: &ListedOrg) -> bool {
        self.signing()
            .is_some_and(|signing| listed.lists_device(signing))
    }

    /// Whether `listing` lists `public` in each org it has to be listed in. An org that the listing does not have lists nothing.
    fn is_met(&self, listing: &Listing, public: &PublicKey) -> bool {
        let is_taken = match self {
            Self::AnyOrg | Self::Replacing { .. } => lists(listing, public),
            Self::RefusedBy { org, .. } => listing
                .orgs
                .iter()
                .any(|listed| listed.org == *org && listed.keys.contains(public)),
        };
        let is_lost = |listed: &ListedOrg| self.signs_for(listed) && !listed.keys.contains(public);
        is_taken && !listing.orgs.iter().any(is_lost)
    }

    /// The orgs that have still to list `public`: the one that did not take the device first, then those that list the device
    /// that signs, in the order of `listing`. Where any org of the account would do, it is named only when there is one, since
    /// naming several would say that each of them is needed.
    fn open_orgs(&self, listing: &Listing, public: &PublicKey) -> Vec<Id> {
        let is_open = |org: &Id| {
            !listing
                .orgs
                .iter()
                .any(|listed| listed.org == *org && listed.keys.contains(public))
        };
        let refused_by = match self {
            Self::RefusedBy { org, .. } => Some(org),
            Self::AnyOrg | Self::Replacing { .. } => None,
        };
        let signed_for = listing.orgs.iter().filter(|listed| self.signs_for(listed));
        let named: Vec<Id> = refused_by
            .into_iter()
            .chain(
                signed_for
                    .map(|listed| &listed.org)
                    .filter(|org| Some(*org) != refused_by),
            )
            .filter(|org| is_open(org))
            .cloned()
            .collect();
        let is_any_enough = refused_by.is_none() && named.is_empty() && !lists(listing, public);
        match listing.orgs.as_slice() {
            [only] if is_any_enough => vec![only.org.clone()],
            _ => named,
        }
    }
}

/// Where a pairing stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingStage {
    /// Asked, and the node does not list this key yet in the orgs that are awaited.
    Waiting,
    /// The node no longer holds the request open, and does not list this key in the orgs that are awaited: a person asks again.
    /// An approval that the node took while the request was open can still add the key, so the list is read on.
    Ended,
    /// The node lists this key as a device of the account in the orgs that are awaited.
    Added,
}

/// One key asking to be added to one account on one home node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    scope: KeyScope,
    public: PublicKey,
    awaited: Awaited,
    stage: PairingStage,
    /// Where the request is approved, as the last read of the node's list said; none until a list has been read.
    approval: Option<Approval>,
    /// The node's list as it was last read; none until one has been.
    listing: Option<Listing>,
}

/// The request the app makes for `key`: its label, the public key read from the key itself and the custody only a
/// qualified key can ask for.
pub fn device_request<K: RawKey>(key: &DeviceKey<K>, label: &str) -> DeviceRequestInput {
    DeviceRequestInput {
        label: label.to_owned(),
        public_key: key.public().clone(),
        custody: Some(key.qualified().requested_custody()),
    }
}

/// Whether the account's devices, in any org, include a device with exactly this public key.
fn lists(listing: &Listing, public: &PublicKey) -> bool {
    listing
        .orgs
        .iter()
        .flat_map(|org| &org.keys)
        .any(|key| key == public)
}

impl Pairing {
    /// Asks `node` to add `key`, which is for the pair of home node and account the key itself names: a node of another
    /// pair is not asked. The request is waiting only when the node's answer is for this key, and it waits for any org until
    /// `awaiting` says which.
    pub fn ask<K: RawKey>(
        node: &mut impl DeviceNode,
        key: &DeviceKey<K>,
        label: &str,
    ) -> Result<Self, NotPaired> {
        if node.scope() != key.scope() {
            return Err(NotPaired::WrongNode);
        }
        let answer = node
            .ask(&device_request(key, label))
            .map_err(NotPaired::Node)?;
        if answer.public_key != *key.public() || answer.device_id != key.public().device_id() {
            return Err(NotPaired::AnswerForAnotherKey);
        }
        // The list is read at once for where to approve; a list that cannot be read leaves that unsaid, and "added" is
        // decided on a later read.
        let listing = node.devices().ok();
        let approval = listing
            .as_ref()
            .map(|listing| Approval::of(listing, key.public()));
        Ok(Self {
            scope: key.scope().clone(),
            public: key.public().clone(),
            awaited: Awaited::AnyOrg,
            stage: PairingStage::Waiting,
            approval,
            listing,
        })
    }

    /// A request that ended, for the pictures of hosted captures: no key is held for `public`, and no node was asked.
    #[cfg(feature = "capture-fixtures")]
    #[must_use]
    pub fn ended_for_captures(scope: KeyScope, public: PublicKey) -> Self {
        Self {
            scope,
            public,
            awaited: Awaited::AnyOrg,
            stage: PairingStage::Ended,
            approval: None,
            listing: None,
        }
    }

    /// A request that waits, for the pictures of hosted captures: no key is held for `public`, no node was asked, and `listing`
    /// stands for what its last read said.
    #[cfg(feature = "capture-fixtures")]
    #[must_use]
    pub fn waiting_for_captures(scope: KeyScope, public: PublicKey, listing: Listing) -> Self {
        Self {
            scope,
            approval: Some(Approval::of(&listing, &public)),
            public,
            awaited: Awaited::AnyOrg,
            stage: PairingStage::Waiting,
            listing: Some(listing),
        }
    }

    /// The code the person compares on the other device: the key's own, never one the node says.
    pub fn code(&self) -> String {
        self.public.pairing_code()
    }

    /// The device id the key has as a device, which the node derives from it too.
    pub fn device_id(&self) -> Id {
        self.public.device_id()
    }

    /// Where the request is approved, once a list has been read.
    pub fn approval(&self) -> Option<&Approval> {
        self.approval.as_ref()
    }

    /// The node's list as it was last read, once one has been.
    pub fn listing(&self) -> Option<&Listing> {
        self.listing.as_ref()
    }

    /// The device of the old key that the app signs with while this one waits, and the orgs that list it as the node was last
    /// read: nothing is signed with it for any other. None when the app signs with no key or with this very one, and when no
    /// list has been read.
    pub fn old_key(&self) -> Option<(Id, BTreeSet<Id>)> {
        let signing = self.awaited.signing()?;
        if *signing == self.device_id() {
            return None;
        }
        Some((signing.clone(), self.listing.as_ref()?.orgs_with(signing)))
    }

    /// The orgs that the request still waits for, as the node's list was last read: none once it is added or ended, and none
    /// where any of several orgs would do. An org that did not take the device is named before a list has been read.
    pub fn awaited_orgs(&self) -> Vec<Id> {
        match (self.stage, &self.listing) {
            (PairingStage::Added | PairingStage::Ended, _) => Vec::new(),
            (PairingStage::Waiting, Some(listing)) => self.awaited.open_orgs(listing, &self.public),
            (PairingStage::Waiting, None) => {
                self.awaited.open_orgs(&Listing::default(), &self.public)
            }
        }
    }

    pub fn stage(&self) -> PairingStage {
        self.stage
    }

    pub fn scope(&self) -> &KeyScope {
        &self.scope
    }

    /// The pairing that is added once the orgs of `awaited` list the key, from its next read on.
    #[must_use]
    pub fn awaiting(self, awaited: Awaited) -> Self {
        Self { awaited, ..self }
    }

    /// Whether `listing` says which requests the node holds open and this key's is none of them, while an awaited org lacks the
    /// key. A list that does not say which are open ends nothing.
    fn has_ended(&self, listing: &Listing) -> bool {
        let is_let_go = listing
            .requests
            .as_ref()
            .is_some_and(|open| !open.contains(&self.public));
        is_let_go && !self.awaited.is_met(listing, &self.public)
    }

    /// The pairing after reading `node`'s list: added when the awaited orgs list this key; when they do not, waiting while the
    /// node holds the request open and ended once it says that it does not. A node that is not this pairing's, or that gives no
    /// answer, leaves the pairing as it was. The first list read for a request that
    /// waits for any org adds nothing: it says first whether an old key is in use, whose orgs are awaited then (`open_old_key`).
    pub fn checked(&self, node: &mut impl DeviceNode) -> Result<Self, NotPaired> {
        if node.scope() != &self.scope {
            return Err(NotPaired::WrongNode);
        }
        let list = node.devices().map_err(NotPaired::Node)?;
        let is_first_of_any = self.awaited == Awaited::AnyOrg && self.listing.is_none();
        let stage = if !is_first_of_any && self.awaited.is_met(&list, &self.public) {
            PairingStage::Added
        } else if self.has_ended(&list) {
            PairingStage::Ended
        } else {
            PairingStage::Waiting
        };
        Ok(Self {
            stage,
            approval: Some(Approval::of(&list, &self.public)),
            listing: Some(list),
            ..self.clone()
        })
    }
}
