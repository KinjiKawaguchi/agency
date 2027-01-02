//! The versions of an org that a push pass reads to say what changed. One that this node kept and cannot read counts there as
//! one that it does not keep: it keeps back what would be told of it, and no other notice. Whoever reads the history still
//! gets the error (`audit`), so that a gap never looks like a whole list. The pass names each, for the node's log.
use crate::node::Node;
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::collections::BTreeSet;

/// A version of an org that a pass could not read.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnreadVersion {
    pub org: Id,
    pub version: u64,
}

impl UnreadVersion {
    /// What the node's log says of it.
    pub fn line(&self) -> String {
        let Self { org, version } = self;
        format!(
            "version {version} of the org {org} cannot be read: no push tells what an agent changed in it or in the version after it, and `agency audit --org {org}` says why"
        )
    }
}

/// The version `version` of `org` that this node kept; `None` for one it keeps none of, and for one that it cannot read,
/// which `unread` then has.
pub(crate) fn readable(
    node: &Node,
    org: &Id,
    version: u64,
    unread: &mut BTreeSet<UnreadVersion>,
) -> Option<SignedOrg> {
    node.store()
        .load_org_version(org, version)
        .unwrap_or_else(|_| {
            unread.insert(UnreadVersion {
                org: org.clone(),
                version,
            });
            None
        })
}
