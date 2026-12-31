//! What the custody rule of an approval asks of the org's past (`agency_proto::root_approval::OrgPast`), read from what
//! this node keeps: the ids the org's versions had, and the seats someone is on the way to.
//!
//! A caller that signs reads it under the lock of the org's versions and the write lock, where links are made and claims
//! are redeemed, so that none comes between the rule and the signature.
use crate::error::Result;
use crate::node::Node;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::root_approval::{asks_the_past, OrgPast};
use agency_proto::Id;

/// The past that `draft`, the version after `current`, is judged with. The versions are read only for a draft that adds
/// an entry: any other is judged without them, and an unknown past never lets a browser approve more.
pub(crate) fn past_for(node: &Node, current: &SignedOrg, draft: &OrgDefinition) -> Result<OrgPast> {
    let org = &current.body.org;
    let past = if asks_the_past(&current.body, draft) {
        ids_past(node, current)
    } else {
        OrgPast::unknown()
    };
    let claimed = crate::claims::awaited_seats(node, org)?;
    let invited = crate::invites::awaited_seats(node, org)?;
    Ok(past.with_awaited_seats(claimed.into_iter().chain(invited)))
}

/// The ids of every version of the org. Unknown when this node did not keep one or cannot read it.
fn ids_past(node: &Node, current: &SignedOrg) -> OrgPast {
    let org: &Id = &current.body.org;
    let versions: Option<Vec<SignedOrg>> = (1..current.body.version)
        .map(|version| node.store().load_org_version(org, version).ok().flatten())
        .collect();
    versions.map_or_else(OrgPast::unknown, |versions| {
        OrgPast::of(versions.iter().map(|one| &one.body).chain([&current.body]))
    })
}
