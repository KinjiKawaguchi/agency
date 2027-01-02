//! Which of the held changes still wait for the root key, and which were signed: both rest on the version that a change's
//! signing mark names.
use super::PendingRootChange;
use crate::error::{Error, Result};
use crate::node::Node;
use crate::push_events::is_warning_owed;
use crate::push_versions::UnreadVersion;
use std::collections::BTreeSet;

/// Where a held change stands.
pub(crate) enum Standing {
    Waits,
    /// Signed, in this version.
    Signed(u64),
    /// Its signing was begun in this version, which cannot be read: it may wait or be signed.
    Unknown(u64),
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
                Ok(Standing::Unknown(mark.version))
            }
        }
    }

    /// Whether the change is kept past its time: it may have been signed in a version that cannot be read, or a warning
    /// that it was signed on a device's approval is still to reach one of the owner's devices.
    fn outlives_its_time(&self, node: &Node) -> Result<bool> {
        match self.signed_in(node) {
            Err(_) => Ok(true),
            Ok(None) => Ok(false),
            Ok(Some(version)) => Ok(self.approvals_in(version).next().is_some()
                && is_warning_owed(node, &self.notice_id(), version)?),
        }
    }
}

/// The changes that wait for the owner, oldest first; expired ones are dropped on the way, but for those that outlive
/// their time, which are in no list.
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
            if one.outlives_its_time(node)? {
                continue;
            }
            crate::invites::release_held_invite(node, &one)?;
            node.store().remove_pending_root(&one.id)?;
        } else if matches!(one.standing(node, on_unread)?, Standing::Waits) {
            kept.push(one);
        }
    }
    Ok(kept)
}
