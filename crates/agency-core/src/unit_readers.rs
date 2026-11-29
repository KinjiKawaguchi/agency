//! How a node reads versions a unit's key signed (agency#684): what `receive` checks of one before its locks, and
//! which version an invite's read answers.
use crate::node::Node;
use agency_proto::org::SignedOrg;

/// Whether a unit's key of `current` signed `doc` and the sequencer key of `current` marked it: before the lock, so that
/// a delegation's key alone, without the root's node, never makes this node wait for its write lock. What the key may
/// change is checked with the rest of the version.
pub(crate) fn is_by_unit_key(current: &SignedOrg, doc: &SignedOrg) -> bool {
    let Some(unit) = &doc.unit else {
        return false;
    };
    current
        .body
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)
        .is_some_and(|one| {
            doc.signer == one.account
                && doc.verify_unit(&one.public_key)
                && agency_proto::unit_keys::is_marked(&current.body, doc)
        })
}

/// For an invite: the newest version the root key signed, which the joiner checks against the link's fingerprint
/// before it says anything. A version a unit's key signed proves nothing about the root key, and the joiner takes
/// the versions after it once it is a member (agency#684).
pub(crate) fn last_by_root(node: &Node, latest: SignedOrg) -> SignedOrg {
    let org = latest.body.org.clone();
    let mut version = latest.body.version;
    let mut doc = latest.clone();
    while doc.unit.is_some() && version > 1 {
        version -= 1;
        match node.store().load_org_version(&org, version) {
            Some(before) => doc = before,
            None => return latest,
        }
    }
    doc
}
