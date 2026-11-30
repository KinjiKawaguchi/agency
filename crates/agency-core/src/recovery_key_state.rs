//! Whether an org has a recovery key, and since when, for a settings screen (`OrgRef::recovery_key`). The key's
//! public half is in the signed definition (`root.recovery`); when it was made is the time of the version that set
//! the current one, found among the versions this node keeps. Nothing of the key itself leaves this module.
use crate::node::Node;
use agency_proto::client::RecoveryKeyState;
use agency_proto::org::SignedOrg;

/// `doc`'s recovery key state, reading earlier versions from this node's store.
pub fn state(node: &Node, doc: &SignedOrg) -> RecoveryKeyState {
    let org = &doc.body.org;
    state_of(doc, |version| node.store().load_org_version(org, version))
}

/// The state of `doc`, with `load` giving the version of a number when this node keeps it. The versions kept run
/// without a gap up to `doc`'s, so a binary search finds both where they begin and where the current key came in:
/// a recovery key, once set, is changed only by a version that sets another.
pub fn state_of(doc: &SignedOrg, load: impl Fn(u64) -> Option<SignedOrg>) -> RecoveryKeyState {
    let Some(current) = doc.body.root.recovery.as_ref() else {
        return RecoveryKeyState {
            is_set: false,
            made_at: None,
        };
    };
    let latest = doc.body.version;
    let first_kept = first(1, latest, |version| {
        version == latest || load(version).is_some()
    });
    let has_current = |version: u64| {
        let found = if version == latest {
            Some(doc.clone())
        } else {
            load(version)
        };
        found.is_some_and(|one| one.body.root.recovery.as_ref() == Some(current))
    };
    let came_in = first(first_kept, latest, has_current);
    // Set in the first version kept, after an earlier one this node does not keep: when is not known here.
    let is_known = came_in > first_kept || first_kept == 1;
    let made_at = is_known
        .then(|| load_or_doc(doc, came_in, &load))
        .flatten()
        .map(|one| one.body.at);
    RecoveryKeyState {
        is_set: true,
        made_at,
    }
}

fn load_or_doc(
    doc: &SignedOrg,
    version: u64,
    load: &impl Fn(u64) -> Option<SignedOrg>,
) -> Option<SignedOrg> {
    if version == doc.body.version {
        Some(doc.clone())
    } else {
        load(version)
    }
}

/// The lowest version in `low..=high` for which `holds` is true, given that it holds for `high` and, once true,
/// for every version above.
fn first(low: u64, high: u64, holds: impl Fn(u64) -> bool) -> u64 {
    let (mut low, mut high) = (low, high);
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    high
}

#[cfg(test)]
mod tests;
