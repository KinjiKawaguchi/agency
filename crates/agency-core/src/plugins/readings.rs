//! What the node knows of the reads of the attachments since it started, in memory only: how the last read of each
//! attachment as it is now ended, when a read last ran each plugin for an org and a unit (however it was attached since),
//! which attachments are being read, and when the next read may start.
use super::reads::AttachmentOf;
use crate::node::Node;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::plugin::UnreadableReason;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

/// How long after the read before it the next read starts, so that the reads of a node do not start together. It holds
/// across passes: a read never starts sooner than this after the last one started.
pub(super) const START_GAP: Duration = Duration::seconds(1);

/// How the last read of an attachment since it was made, and since the node started, ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastRead {
    pub ended: OffsetDateTime,
    /// None when it gave a good answer.
    pub failure: Option<UnreadableReason>,
}

#[derive(Default)]
struct Known {
    last: HashMap<AttachmentOf, LastRead>,
    /// When the last read that ran the plugin ended, for its org, unit and plugin. Making an attachment again or taking
    /// it away does not clear it, so that neither starts a read sooner than the protocol's floor.
    ran: HashMap<AttachmentOf, OffsetDateTime>,
    reading: HashSet<AttachmentOf>,
    next_start: Option<OffsetDateTime>,
}

/// The reads since the node started (see the module).
#[derive(Default)]
pub struct Readings(Mutex<Known>);

impl Readings {
    pub fn last(&self, attachment: &AttachmentOf) -> Option<LastRead> {
        self.known().last.get(attachment).copied()
    }

    pub(super) fn ran(&self, attachment: &AttachmentOf) -> Option<OffsetDateTime> {
        self.known().ran.get(attachment).copied()
    }

    /// Notes how a read ended; `has_run` when it ran the plugin's `read`.
    pub(super) fn ended(&self, attachment: &AttachmentOf, last: LastRead, has_run: bool) {
        let mut known = self.known();
        if has_run {
            known.ran.insert(attachment.clone(), last.ended);
        }
        known.last.insert(attachment.clone(), last);
    }

    /// When a read of the attachment last ran the plugin, without how its last read ended.
    pub(super) fn ran_only(&self, attachment: &AttachmentOf, ended: OffsetDateTime) {
        self.known().ran.insert(attachment.clone(), ended);
    }

    /// Forgets how the last read of an attachment that was made again or taken away ended, and keeps when it ran.
    pub(super) fn forget(&self, attachment: &AttachmentOf) {
        self.known().last.remove(attachment);
    }

    /// When the next read starts, if it is to start at `now`: at `now`, or `START_GAP` after the last one started.
    pub(super) fn start_at(&self, now: OffsetDateTime) -> OffsetDateTime {
        let mut known = self.known();
        let at = start_after(known.next_start, now);
        known.next_start = Some(at + START_GAP);
        at
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// When a read due at `now` starts: at once, unless the next start the last one left is later.
fn start_after(next_start: Option<OffsetDateTime>, now: OffsetDateTime) -> OffsetDateTime {
    next_start.map_or(now, |next| next.max(now))
}

/// An attachment being read, until it is dropped: no other read of it starts meanwhile.
pub(super) struct BeingRead {
    node: Arc<Node>,
    attachment: AttachmentOf,
}

impl BeingRead {
    /// `attachment`, unless a read of it is under way. The guard is made only for one taken here: dropping one lets the
    /// attachment go, so one made for an attachment another read has would let it go while it is still read.
    pub(super) fn take(node: &Arc<Node>, attachment: AttachmentOf) -> Option<Self> {
        let is_free = node
            .plugin_readings()
            .known()
            .reading
            .insert(attachment.clone());
        is_free.then(|| Self {
            node: Arc::clone(node),
            attachment,
        })
    }
}

impl Drop for BeingRead {
    fn drop(&mut self) {
        self.node
            .plugin_readings()
            .known()
            .reading
            .remove(&self.attachment);
    }
}
