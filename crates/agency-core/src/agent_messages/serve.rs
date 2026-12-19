//! The sender's team's node gives an agent message back to the node that was told of it. That read is the proof of
//! where the message came from, so it is answered only for a message this node holds for a team it runs.
use super::SentState;
use crate::agent_keys;
use crate::error::{Error, Result};
use crate::node::Node;
use crate::read_auth::{verify_read_once, ReadAuth};
use crate::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::{EnvelopeId, Id};

/// The agent message `id` an agent of `from_team` wrote, to a signed read by a member or a node account of the org.
/// The reader is not tied to the addressee's team (the definition does not say which account runs a team's node): the
/// id is 16 random bytes that only the addressee's team's node was told. One that expired, or that this node does not
/// hold, is not found, and so is one the addressee's node took or refused already.
pub fn read_back(
    node: &Node,
    org: &Id,
    from_team: &Id,
    id: &EnvelopeId,
    auth: &ReadAuth,
) -> Result<MessageFromAgent> {
    let path = routes::agent_message(org, from_team, id);
    let doc = crate::unseen::stored_definition(node, org)?;
    let is_here = node.runs_here(org, from_team);
    verify_read_once(
        node,
        doc.as_ref().map(|doc| &doc.body),
        is_here,
        auth,
        "GET",
        &path,
    )?;
    let now = node.now();
    // A message written with an agent key is given back only while a grant holds that key.
    let holding = node
        .store()
        .agent_keys()
        .map(|grants| agent_keys::holding(&grants, now))
        .unwrap_or_default();
    node.store()
        .agent_messages_sent(org)?
        .into_iter()
        // Once the addressee's node took or refused it, no one needs it back.
        .filter(|record| record.state == SentState::Queued)
        .filter(|record| {
            record
                .agent_key
                .as_ref()
                .is_none_or(|fingerprint| holding.contains(fingerprint))
        })
        .map(|record| record.message)
        .find(|message| &message.id == id && &message.from_team == from_team)
        .filter(|message| !message.is_expired(now))
        .ok_or_else(|| Error::not_found("no such agent message"))
}
