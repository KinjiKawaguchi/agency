//! The home node as pairing sees it (`DeviceNode` of `desktop-decide`), over the Client API: `POST /api/devices/requests`
//! and `GET /api/devices` through the signed-in client. Only keys and one device id leave the node's answers, so a field
//! a newer node adds changes nothing, and a value that cannot be read is a failure, never a stand-in.
mod screen;

use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use desktop_client::devices::{DeviceListing, RequestAnswer, RequestKept};
use desktop_client::signin::{KeptFor, TokenKey};
use desktop_client::{Error, ReadClient, ReadTransport, WriteTransport};
use desktop_decide::{
    AccountOrgs, AskedFor, DeviceNode, KeyScope, ListedOrg, Listing, NodeFailure,
};

pub use desktop_decide::{Approval, ApprovalOrg};
pub use screen::{Failure, MOST_NAME_CHARACTERS, NameProblem, Screen, name_problem};

/// A signed-in client of one home node and account. The pair is the one the client's token was kept for (`KeptFor`),
/// and no caller gives it: a scope that is not the token's would let a request go out under a pair the key is not for.
pub struct HttpDeviceNode<T> {
    client: ReadClient<T>,
    scope: KeyScope,
}

impl<T: ReadTransport + KeptFor> HttpDeviceNode<T> {
    /// The node of `client`, scoped to the origin and account its token was kept for. An account that is no
    /// identifier of the protocol cannot name a pair a key is kept for, so it gives no node.
    pub fn new(client: ReadClient<T>) -> Result<Self, NodeFailure> {
        let kept = client.transport().kept_for();
        let scope =
            KeyScope::of_sign_in(kept.origin(), kept.account()).map_err(|_| NodeFailure::Other)?;
        Ok(Self { client, scope })
    }
}

impl<T> HttpDeviceNode<T> {
    /// The client the node asked with, to give back what the same sign-in posts once the app is added: the node is
    /// consumed, so no node keeps a client that something else posts through.
    pub fn into_client(self) -> ReadClient<T> {
        self.client
    }
}

/// The pair of the node is the one its client's token was kept for, from the transport it was built with: no
/// constructor takes an origin or an account as text, so this says no pair that the token was not kept for.
impl<T: ReadTransport + KeptFor> KeptFor for HttpDeviceNode<T> {
    fn kept_for(&self) -> &TokenKey {
        self.client.transport().kept_for()
    }
}

impl<T: ReadTransport + WriteTransport> DeviceNode for HttpDeviceNode<T> {
    fn scope(&self) -> &KeyScope {
        &self.scope
    }

    fn ask(&mut self, input: &DeviceRequestInput) -> Result<AskedFor, NodeFailure> {
        let body = serde_json::to_vec(input).map_err(|_| NodeFailure::Other)?;
        let answer = self.client.post_device_request(&body).map_err(failure_of)?;
        asked_for(answer)
    }

    fn devices(&mut self) -> Result<Listing, NodeFailure> {
        listing_of(self.client.devices().map_err(failure_of)?)
    }
}

/// The orgs the account belongs to, from the node's answer for the account (`/api/me`), which is not the device listing: a
/// key is forgotten only when every one of these is in the listing, and an org the listing leaves out keeps it.
impl<T: ReadTransport> AccountOrgs for HttpDeviceNode<T> {
    fn orgs(&mut self) -> Result<Vec<Id>, NodeFailure> {
        let me = self.client.me().map_err(failure_of)?;
        me.orgs
            .iter()
            .map(|org| Id::parse(&org.id).map_err(|_| NodeFailure::Other))
            .collect()
    }
}

/// Why a read or a post gave no answer, as pairing tells it.
fn failure_of(error: Error) -> NodeFailure {
    match error {
        Error::Transport => NodeFailure::Unreachable,
        Error::SignInNotTaken | Error::Redirect => NodeFailure::SignInGone,
        Error::NotAdmitted | Error::Rejected(_) => NodeFailure::Refused,
        _ => NodeFailure::Other,
    }
}

/// What the node kept of the request, or why it did not.
fn asked_for(answer: RequestAnswer) -> Result<AskedFor, NodeFailure> {
    match answer {
        RequestAnswer::Kept(RequestKept {
            public_key,
            device_id,
        }) => Ok(AskedFor {
            public_key: PublicKey::try_from(public_key).map_err(|_| NodeFailure::Other)?,
            device_id: Id::parse(&device_id).map_err(|_| NodeFailure::Other)?,
        }),
        RequestAnswer::SignInGone => Err(NodeFailure::SignInGone),
        RequestAnswer::KeyRevoked => Err(NodeFailure::KeyRevoked),
        RequestAnswer::Refused(_) => Err(NodeFailure::Refused),
        RequestAnswer::NotAnswering => Err(NodeFailure::Unreachable),
    }
}

/// The keys and the labels each org lists, and the command the node gave for approving on its machine. A key this app cannot read (one of a kind a newer node has) is left out, as it can never be
/// the app's own; an org the node names with something that is no identifier makes the list unreadable.
fn listing_of(listing: DeviceListing) -> Result<Listing, NodeFailure> {
    let orgs = listing
        .orgs
        .into_iter()
        .map(|org| {
            Ok(ListedOrg {
                org: Id::parse(&org.org).map_err(|_| NodeFailure::Other)?,
                keys: org
                    .keys
                    .into_iter()
                    .filter_map(|key| PublicKey::try_from(key).ok())
                    .collect(),
                labels: org.labels,
            })
        })
        .collect::<Result<Vec<_>, NodeFailure>>()?;
    // A key this app cannot read cannot be its own, so a request that holds one is left out, as a listed device is.
    let requests = listing.requests.map(|asked| {
        asked
            .into_iter()
            .filter_map(|request| PublicKey::try_from(request).ok())
            .collect()
    });
    Ok(Listing {
        orgs,
        node_command: listing.node_command,
        requests,
    })
}
