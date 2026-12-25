//! What the app signs with once it is added: one key for the decide box and the talk box, and the posts of the one client
//! that the key's pair came from.
use crate::inbox::confirm::{Deliver, Ready, Signing};
use crate::talk::{PostMessage, PostOpener, TalkReady, TalkSigning};
use agency_proto::{Envelope, Id, Signed};
use desktop_client::{
    Error, ReadTransport, WriteTransport, decisions::DecisionAnswer, signin::KeptFor,
};
use desktop_decide::{DeviceKey, RawKey, SendFailure};
use desktop_pairing::HttpDeviceNode;
use desktop_talk::Place;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The signing state of both boxes and the post of a message. They are made together, from one key and one node, so the
/// signer of a document and the client that posts it are one sign-in's, and the two boxes ask the same key, one at a time.
pub struct Signers {
    pub decisions: Signing,
    pub messages: TalkSigning,
    pub post: PostOpener,
}

/// The orgs that the boxes sign for with the key they have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SignsFor {
    /// Every org of the account: whether one takes the device is its answer.
    #[default]
    EveryOrg,
    /// These alone: the key is an old one that a new one replaces, and only these list it.
    Only(BTreeSet<Id>),
}

impl SignsFor {
    pub fn includes(&self, org: &str) -> bool {
        match self {
            Self::EveryOrg => true,
            Self::Only(orgs) => orgs.iter().any(|one| one.as_str() == org),
        }
    }
}

/// The posts of one client: a message to the place of a conversation, and a decision to the team it names.
pub struct NodePosts {
    pub messages: PostOpener,
    pub decisions: Deliver,
}

/// A node whose own client posts what the key signs, and which gives its client up for that.
pub trait Posts {
    /// The posts of the node's client. Consumes the node.
    fn into_posts(self) -> NodePosts;
}

impl Signers {
    /// The device whose key signs.
    pub(super) fn device(&self) -> Option<&Id> {
        self.decisions.device()
    }

    /// `key` signing for the pair `node`'s client says (`KeptFor`), or nothing for a key of another pair.
    pub(super) fn of<K, N>(key: DeviceKey<K>, node: N) -> Option<Self>
    where
        K: RawKey + Send + 'static,
        N: KeptFor + Posts,
    {
        let ready = TalkReady::of(key, &node).ok()?;
        let NodePosts {
            messages,
            decisions,
        } = node.into_posts();
        let (signer, provider) = ready.parts();
        Some(Self {
            decisions: Signing::Ready(Box::new(Ready {
                signer,
                provider,
                deliver: decisions,
            })),
            messages: TalkSigning::Ready(Box::new(ready)),
            post: messages,
        })
    }
}

impl<T> Posts for HttpDeviceNode<T>
where
    T: ReadTransport + WriteTransport + Send + Sync + 'static,
{
    fn into_posts(self) -> NodePosts {
        let client = Arc::new(self.into_client());
        let deciding = client.clone();
        NodePosts {
            messages: Arc::new(move |place: &Place| {
                let (client, org, team) = (client.clone(), place.org.clone(), place.team.clone());
                let post: PostMessage =
                    Arc::new(move |body: &[u8]| client.post_message(&org, &team, body));
                post
            }),
            decisions: Arc::new(move |document: &Signed<Envelope>| {
                let body = serde_json::to_vec(&serde_json::json!({ "envelope": document }))
                    .map_err(|_| SendFailure::Other)?;
                let (org, team) = (document.body.org.as_str(), document.body.team.as_str());
                delivered(deciding.post_decision(org, team, &body))
            }),
        }
    }
}

/// How the node's answer to a decision reads to the person. Only a decision the node has is a success.
pub(super) fn delivered(answer: Result<DecisionAnswer, Error>) -> Result<(), SendFailure> {
    match answer {
        Ok(DecisionAnswer::Taken) => Ok(()),
        Ok(DecisionAnswer::DeviceNotAccepted) => Err(SendFailure::DeviceNotAccepted),
        Ok(DecisionAnswer::Refused) => Err(SendFailure::Refused),
        Ok(DecisionAnswer::SignInGone) => Err(SendFailure::SignInGone),
        Ok(DecisionAnswer::NotAnswering) => Err(SendFailure::Unreachable),
        Ok(DecisionAnswer::Busy) | Err(_) => Err(SendFailure::Other),
    }
}
