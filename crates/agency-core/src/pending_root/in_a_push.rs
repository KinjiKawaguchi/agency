//! What a push says of a held change. A push leaves the org's machines and lights up a locked screen, and holds a bounded
//! message, so a version an agent signed is said in the words of `change_notice`.
use super::{PendingRootChange, RootChange};
use crate::change_notice::noticed;
use crate::error::Result;
use crate::node::Node;
use agency_proto::org::{printable, SignedOrg};
use agency_proto::OrgDefinition;

/// What the words of a version an agent signed begin with: whose it is, before what it changes.
pub(super) fn opening_of(held: &SignedOrg) -> String {
    let unit = held.unit.as_ref().map_or("?", |unit| unit.as_str());
    format!(
        "sign what the agent {} changed in unit {unit}: ",
        held.signer
    )
}

impl PendingRootChange {
    /// `what`, and for a version an agent signed what its notice says, by the fields its sentences have over the version
    /// it was signed after. Sentences of another release have none, and are said as they are. `None` where this node
    /// keeps no such version: nothing tells then what to withhold, and the notice says only that a change waits.
    pub(crate) fn what_in_a_push(&self, node: &Node) -> Result<Option<String>> {
        let RootChange::Unit { held, .. } = &self.change else {
            return Ok(Some(self.what()));
        };
        let signed_after = held.body.version.saturating_sub(1);
        let before = node.store().load_org_version(&self.org, signed_after)?;
        Ok(before.and_then(|before| self.noticed_over(&before.body)))
    }

    fn noticed_over(&self, before: &OrgDefinition) -> Option<String> {
        let RootChange::Unit { held, changes } = &self.change else {
            return None;
        };
        let details = self.details_in(before);
        let words = noticed(&opening_of(held), changes, details.as_deref());
        Some(printable(&words))
    }
}

#[cfg(test)]
mod tests;
