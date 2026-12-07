//! The versions of an org's definition this node kept, read one by one: a number this node kept no version of is
//! skipped, and a version it kept and cannot read is an error that ends the walk, never a gap in it.
use crate::node::Node;
use crate::Result;
use agency_proto::org::SignedOrg;
use agency_proto::Id;

/// The versions of `org` among `versions` that this node kept, in the order given and read as they are asked for.
pub(crate) fn kept_among<'a>(
    node: &'a Node,
    org: &'a Id,
    versions: impl Iterator<Item = u64> + 'a,
) -> impl Iterator<Item = Result<SignedOrg>> + 'a {
    versions.filter_map(move |version| node.store().load_org_version(org, version).transpose())
}
