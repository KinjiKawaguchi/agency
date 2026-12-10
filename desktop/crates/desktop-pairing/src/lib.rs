//! The home node as pairing sees it (`DeviceNode` of `desktop-decide`), over the Client API: `POST /api/devices/requests`
//! and `GET /api/devices` through the signed-in client. Only keys and one device id leave the node's answers, so a field
//! a newer node adds changes nothing, and a value that cannot be read is a failure, never a stand-in.
use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use desktop_client::devices::{DeviceListing, RequestAnswer, RequestKept};
use desktop_client::{Error, ReadClient, ReadTransport, WriteTransport};
use desktop_decide::{AskedFor, DeviceNode, KeyScope, ListedOrg, Listing, NodeFailure};

/// A signed-in client of one home node and account: the pair its scope names.
pub struct HttpDeviceNode<T> {
    client: ReadClient<T>,
    scope: KeyScope,
}

impl<T> HttpDeviceNode<T> {
    /// `client` is signed in to the home node and account of `scope`.
    pub fn new(client: ReadClient<T>, scope: KeyScope) -> Self {
        Self { client, scope }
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

/// The keys each org lists. A key this app cannot read (one of a kind a newer node has) is left out, as it can never be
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
            })
        })
        .collect::<Result<Vec<_>, NodeFailure>>()?;
    Ok(Listing { orgs })
}
