//! What a caller of the federation routes learns before it is authenticated: nothing about what this
//! node holds. An unknown org or team, a missing, malformed, stale, or wrong signature, a non-member,
//! and a key that is not the one required all get the same `NotFound` with the same message. Each also
//! spends one signature check, so an answer about something that does not exist takes about as long
//! as one about something that does. The federation routes bypass Cloudflare Access, so anyone can ask.
//!
//! The real reason travels in the error's `reason`, for the node's own log only.
use crate::error::{Error, Reason};
use agency_proto::{AccountKey, Kind, PublicKey, Signed};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::sync::OnceLock;

/// The message of every unauthenticated refusal.
pub const MESSAGE: &str = "not found";

fn refusal(text: String, is_from_member: bool) -> Error {
    Error {
        reason: Some(Reason {
            text,
            is_from_member,
        }),
        ..Error::not_found(MESSAGE)
    }
}

/// A refusal of a request that no member's valid signature vouches for.
pub fn refused(text: impl Into<String>) -> Error {
    refusal(text.into(), false)
}

/// A refusal of a request with a valid signature by a member or the org's root.
pub fn refused_member(text: impl Into<String>) -> Error {
    refusal(text.into(), true)
}

/// A key that stands in when there is no key to check against. Checking a signature with it costs
/// what checking one with a real Ed25519 key costs; its seed is public, so a check with it never
/// counts as passed.
pub(crate) fn stand_in_key() -> &'static PublicKey {
    static KEY: OnceLock<PublicKey> = OnceLock::new();
    KEY.get_or_init(|| AccountKey::from_seed([0x5a; 32]).public())
}

/// Whether `signed` is signed by `key`. Without a key, it spends the same check on the stand-in key
/// and answers no.
pub(crate) fn check<T: Serialize + DeserializeOwned>(
    signed: &Signed<T>,
    kind: Kind,
    key: Option<&PublicKey>,
) -> bool {
    match key {
        Some(key) => signed.verify(kind, key),
        None => {
            let _ = signed.verify(kind, stand_in_key());
            false
        }
    }
}

/// The stored definition of `org`, for a federation route before it checks any signature (agency#5055). A definition
/// this node keeps and cannot read is taken for none, and its cause goes to the node's log: the route then refuses as it
/// refuses an org the node does not have, with the same checks spent, so that what a non-member learns, and how long it
/// waits, never depends on the stored state of the org.
pub fn stored_definition(
    node: &crate::node::Node,
    org: &agency_proto::Id,
) -> Option<std::sync::Arc<agency_proto::org::SignedOrg>> {
    node.store()
        .load_org_shared(org)
        .unwrap_or_else(|error| {
            node.journal().warn(
                "federation",
                &format!(
                    "a federation request in {org} is answered as for an org this node does not have, since its stored definition cannot be read: {}",
                    error.message
                ),
            );
            None
        })
}

/// Who a check that is shared by a federation route and the node's own paths is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// Another node or a caller of a federation route: a stored definition this node cannot read is taken for none
    /// (`stored_definition`).
    Federation,
    /// The node's owner or the node itself: a stored definition it cannot read is the error that says why.
    Owner,
}

/// The stored definition of `org` as `asker` is answered from.
pub fn definition_for(
    node: &crate::node::Node,
    org: &agency_proto::Id,
    asker: Asker,
) -> Result<Option<std::sync::Arc<agency_proto::org::SignedOrg>>, Error> {
    match asker {
        Asker::Federation => Ok(stored_definition(node, org)),
        Asker::Owner => node.store().load_org_shared(org),
    }
}
