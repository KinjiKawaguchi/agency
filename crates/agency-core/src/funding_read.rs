//! The federation read of this node's funding (docs/protocol.md, "Funding"): each source's usage, for the readers the
//! node's owner listed in `federation.fundingReaders`, and the stranger's refusal for everyone else.
use crate::error::Result;
use crate::node::Node;
use crate::read_auth::{verify_team_read_once, ReadAuth};
use crate::routes;
use crate::unseen;
use agency_proto::funding::{account_for, FundingReading, NodeFunding};
use agency_proto::org::Role;
use agency_proto::{Id, PublicKey};

/// The answer to a signed read of `routes::funding(org)`. Only a reader listed as that member of `org`, signing with the
/// key whose fingerprint the entry pins, is answered; an answerer, an account that only hosts teams and everyone else
/// get the `NotFound` a stranger gets, so the answer does not tell whether this node has funding or a list.
pub fn read_funding(node: &Node, org: &Id, auth: &ReadAuth) -> Result<NodeFunding> {
    let doc = node.store().load_org(org)?;
    let definition = doc.as_ref().map(|doc| &doc.body);
    let path = routes::funding(org);
    let reader = verify_team_read_once(node, definition, doc.is_some(), auth, "GET", &path)?;
    if reader.role == Role::Answerer {
        return Err(unseen::refused_member(format!(
            "a read of the funding by {}, who only answers",
            reader.id
        )));
    }
    let key = reader
        .public_key
        .as_ref()
        .ok_or_else(|| unseen::refused_member("a read of the funding by a member with no key"))?;
    let fingerprint = key.fingerprint();
    let listed = node
        .config()
        .federation
        .funding_readers
        .iter()
        .any(|entry| entry.is(org, &reader.id, &fingerprint));
    if !listed {
        return Err(unseen::refused_member(format!(
            "a read of the funding by {} in {org}, with key {fingerprint}, which federation.fundingReaders does not list",
            reader.id
        )));
    }
    Ok(funding_for(node, key))
}

/// The node's sources as the reader whose account key is `reader` may see them: nothing of how the node reaches them,
/// and the account's hash keyed with the reader's key.
pub fn funding_for(node: &Node, reader: &PublicKey) -> NodeFunding {
    let sources = node.config().funding.into_iter().map(|source| {
        let (windows, read_at) = node.funding().usage(&source);
        let account = node
            .funding()
            .subscription(&source)
            .and_then(|kept| account_for(reader, &kept));
        FundingReading {
            id: source.id,
            label: source.label,
            kind: source.kind,
            windows,
            read_at,
            account,
        }
    });
    NodeFunding {
        sources: sources.collect(),
    }
}
