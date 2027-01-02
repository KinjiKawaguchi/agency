//! Which of the held changes still wait for the root key, and which were signed: both rest on the version that a change's
//! signing mark names.
use super::PendingRootChange;
use crate::error::{Error, Result};
use crate::node::Node;
use crate::push_versions::UnreadVersion;
use std::collections::BTreeSet;

/// Where a held change stands.
pub(crate) enum Standing {
    Waits,
    /// Signed, in this version.
    Signed(u64),
    /// Its signing was begun in a version that cannot be read: it may wait or be signed.
    Unknown,
}

/// What a list of the held changes does with a version that it needs and cannot read: fail with the error, or note the
/// version and go on without the change.
pub(crate) type OnUnread<'a> = &'a mut dyn FnMut(UnreadVersion, Error) -> Result<()>;

/// For a list that a person or an app reads: it is whole, or it is an error.
pub(crate) fn fails(_: UnreadVersion, error: Error) -> Result<()> {
    Err(error)
}

/// For a push: the version goes to `unread`, and its change is told once the version can be read.
pub(crate) fn notes(
    unread: &mut BTreeSet<UnreadVersion>,
) -> impl FnMut(UnreadVersion, Error) -> Result<()> + '_ {
    |version, _| {
        unread.insert(version);
        Ok(())
    }
}

impl PendingRootChange {
    pub(crate) fn standing(&self, node: &Node, on_unread: OnUnread<'_>) -> Result<Standing> {
        match (self.signed_in(node), &self.signing) {
            (Ok(None), _) => Ok(Standing::Waits),
            (Ok(Some(version)), _) => Ok(Standing::Signed(version)),
            (Err(error), None) => Err(error),
            (Err(error), Some(mark)) => {
                on_unread(UnreadVersion::new(self.org.clone(), mark.version), error)?;
                Ok(Standing::Unknown)
            }
        }
    }
}

/// The changes that wait for the owner, oldest first; expired ones are dropped on the way.
pub fn waiting(node: &Node) -> Result<Vec<PendingRootChange>> {
    waiting_or(node, &mut fails)
}

/// `waiting`, with `on_unread` for a version that cannot be read.
pub(crate) fn waiting_or(node: &Node, on_unread: OnUnread<'_>) -> Result<Vec<PendingRootChange>> {
    let mut all = node.store().pending_roots()?;
    all.sort_by_key(|one| one.order);
    let mut kept = vec![];
    for one in all {
        if one.is_expired(node) {
            crate::invites::release_held_invite(node, &one)?;
            node.store().remove_pending_root(&one.id)?;
        } else if matches!(one.standing(node, on_unread)?, Standing::Waits) {
            kept.push(one);
        }
    }
    Ok(kept)
}
