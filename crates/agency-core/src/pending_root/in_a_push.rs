//! What a push says of a held change. A push leaves the org's machines and lights up a locked screen, and holds a bounded
//! message, so a version an agent signed is said in the words of `change_notice`.
use super::{PendingRootChange, RootChange};
use crate::change_notice::noticed;
use crate::change_words::every_change_with_fields;
use crate::node::Node;
use crate::push_versions::{read, UnreadVersion};
use agency_proto::org::SignedOrg;
use agency_proto::OrgDefinition;
use std::result::Result;

/// What the words of a version an agent signed begin with: whose it is, before what it changes.
pub(super) fn opening_of(held: &SignedOrg) -> String {
    let unit = held.unit.as_ref().map_or("?", |unit| unit.as_str());
    format!(
        "sign what the agent {} changed in unit {unit}: ",
        held.signer
    )
}

impl PendingRootChange {
    /// What a push says of the change, where that rests on no other version; `None` for a version an agent signed.
    pub(crate) fn what_alone_in_a_push(&self) -> Option<String> {
        match &self.change {
            RootChange::Unit { .. } => None,
            RootChange::Owner(change) => Some(change.told().unwrap_or_else(|| self.what())),
            RootChange::Join { .. } | RootChange::Device { .. } | RootChange::ClaimSeat { .. } => {
                Some(self.what())
            }
        }
    }

    /// `what_alone_in_a_push`, and for a version an agent signed what its notice says, over the version it was signed after. `None` where
    /// this node keeps no such version, and an error where it cannot read it: nothing tells then what to withhold, and the
    /// notice says only that a change waits.
    pub(crate) fn what_in_a_push(&self, node: &Node) -> Result<Option<String>, UnreadVersion> {
        let RootChange::Unit { held, .. } = &self.change else {
            return Ok(self.what_alone_in_a_push());
        };
        let signed_after = held.body.version.saturating_sub(1);
        let before = read(node, &self.org, signed_after)?;
        Ok(before.map(|before| told_over(&before.body, held)))
    }
}

/// What a notice says of `held`, worked out from the two versions. The sentences it is held with are not read: another
/// release may have worded them, and only the fields of a sentence, which those have not, tell what to withhold.
fn told_over(before: &OrgDefinition, held: &SignedOrg) -> String {
    let (changes, details): (Vec<String>, Vec<_>) = every_change_with_fields(before, &held.body)
        .into_iter()
        .unzip();
    noticed(&opening_of(held), &changes, Some(&details))
}

#[cfg(test)]
mod tests;
