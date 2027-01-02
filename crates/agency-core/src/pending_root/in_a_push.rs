//! What a push says of a held change. A push leaves the org's machines and lights up a locked screen, and holds a bounded
//! message, so a version an agent signed is said in the words of `change_notice`.
use super::{PendingRootChange, RootChange};
use crate::change_notice::noticed;
use crate::change_words::every_change_leading_first;
use crate::node::Node;
use crate::push_versions::{readable, UnreadVersion};
use agency_proto::org::{printable, SignedOrg};
use agency_proto::OrgDefinition;
use std::collections::BTreeSet;

/// What the words of a version an agent signed begin with: whose it is, before what it changes.
pub(super) fn opening_of(held: &SignedOrg) -> String {
    let unit = held.unit.as_ref().map_or("?", |unit| unit.as_str());
    format!(
        "sign what the agent {} changed in unit {unit}: ",
        held.signer
    )
}

impl PendingRootChange {
    /// `what`, and for a version an agent signed what its notice says, over the version it was signed after. `None` where
    /// this node keeps no such version or cannot read it: nothing tells then what to withhold, and the notice says only that
    /// a change waits. Another change that waits is told all the same.
    pub(crate) fn what_in_a_push(
        &self,
        node: &Node,
        unread: &mut BTreeSet<UnreadVersion>,
    ) -> Option<String> {
        let RootChange::Unit { held, .. } = &self.change else {
            return Some(self.what());
        };
        let signed_after = held.body.version.saturating_sub(1);
        readable(node, &self.org, signed_after, unread).map(|before| told_over(&before.body, held))
    }
}

/// What a notice says of `held`, worked out from the two versions. The sentences it is held with are not read: another
/// release may have worded them, and only the fields of a sentence, which those have not, tell what to withhold.
fn told_over(before: &OrgDefinition, held: &SignedOrg) -> String {
    let (changes, details): (Vec<String>, Vec<_>) = every_change_leading_first(before, &held.body)
        .into_iter()
        .unzip();
    printable(&noticed(&opening_of(held), &changes, Some(&details)))
}

#[cfg(test)]
mod tests;
