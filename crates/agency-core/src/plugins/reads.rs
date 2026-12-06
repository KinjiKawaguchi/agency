//! The reads of the attachments ("When it is read, and what is kept" of "Plugins" in docs/protocol.md). The node reads
//! an attachment of a plugin that is on when it is made and then every `everySeconds`, and a failed read again no
//! sooner than that and never within 5 minutes; the reads of one pass start a
//! second apart. Before a read the plugin's settings and limits are checked against its current describe: one that
//! no longer fits them is not run, and its attachment is `settingsChanged` until the owner attaches it again (or
//! corrects the entry). A read that fails describes the plugin again. The last good answer of each attachment is kept
//! on disk, and a failure never replaces it; what the node knows of the failures and of when each read ended is kept in
//! memory only, so a restart reads an attachment again once its kept answer is `everySeconds` old.
use super::described::describe_again;
use super::specs::fits;
use super::{names_unit, PluginState};
use crate::config::PluginConfig;
use crate::error::{Error, Result};
use crate::node::Node;
use crate::ports::PluginRunner;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::plugin::{
    PluginAttachment, ReadAnswer, ReadRequest, UnreadableReason, MIN_EVERY_SECONDS,
};
use agency_proto::{Id, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

/// An attachment's last good answer, as the node keeps it: what the plugin answered and when it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptAnswer {
    pub read_at: Timestamp,
    pub answer: ReadAnswer,
}

/// Which attachment: its org, its unit and its plugin.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AttachmentOf {
    pub org: Id,
    pub unit: Id,
    pub plugin: Id,
}

impl AttachmentOf {
    fn of(attachment: &PluginAttachment) -> Self {
        Self {
            org: attachment.org.clone(),
            unit: attachment.unit.clone(),
            plugin: attachment.plugin.clone(),
        }
    }
}

/// How the last read of an attachment since the node started ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastRead {
    pub ended: OffsetDateTime,
    /// None when it gave a good answer.
    pub failure: Option<UnreadableReason>,
}

/// The last read of each attachment since the node started, in memory.
#[derive(Default)]
pub struct Readings(Mutex<HashMap<AttachmentOf, LastRead>>);

impl Readings {
    pub fn last(&self, attachment: &AttachmentOf) -> Option<LastRead> {
        self.lock().get(attachment).copied()
    }

    fn set(&self, attachment: AttachmentOf, last: LastRead) {
        self.lock().insert(attachment, last);
    }

    /// Forgets the reads of an attachment that was made again or taken away, so that one made again is read at once.
    pub(super) fn forget(&self, attachment: &AttachmentOf) {
        self.lock().remove(attachment);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<AttachmentOf, LastRead>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The shortest wait between two reads of an attachment, failed or not: `MIN_EVERY_SECONDS`, which `PUT` checks, held
/// here too for an attachments file written by hand.
const NEVER_WITHIN: Duration = Duration::seconds(MIN_EVERY_SECONDS as i64);

/// Whether an attachment read every `every` (never under `NEVER_WITHIN`) is due at `now`: when its last read since the
/// start ended `every` ago, or, before any since the start, when its kept answer is `every` old, and at once when it has
/// none.
fn is_due(
    last: Option<LastRead>,
    kept_at: Option<OffsetDateTime>,
    every: Duration,
    now: OffsetDateTime,
) -> bool {
    let every = every.max(NEVER_WITHIN);
    match (last, kept_at) {
        (Some(last), _) => now >= last.ended + every,
        (None, Some(read_at)) => now >= read_at + every,
        (None, None) => true,
    }
}

/// One attachment due for a read, with the entry of its plugin as `config.json` has it now.
struct Due {
    attachment: PluginAttachment,
    plugin: PluginConfig,
}

/// The attachments to read now: of a plugin that is available and on, of a unit its org's definition names, and due.
fn due(node: &Node, state: &PluginState) -> Vec<Due> {
    let config = node.config();
    let now = node.now();
    state
        .attachments
        .iter()
        .filter(|one| state.on.contains(&one.plugin))
        .filter(|one| {
            node.store()
                .load_org_shared(&one.org)
                .is_some_and(|current| names_unit(&current.body, &one.unit))
        })
        .filter_map(|one| {
            let plugin = config.plugin(&one.plugin)?.clone();
            let which = AttachmentOf::of(one);
            let kept_at = kept(node, &which).and_then(|kept| clock::parse(kept.read_at.as_str()));
            let every = Duration::seconds(i64::from(one.every_seconds));
            is_due(node.plugin_readings().last(&which), kept_at, every, now).then(|| Due {
                attachment: one.clone(),
                plugin,
            })
        })
        .collect()
}

/// An attachment's kept answer; one that cannot be read is none, and is written over by the next good answer.
fn kept(node: &Node, attachment: &AttachmentOf) -> Option<KeptAnswer> {
    node.store().plugin_answer(attachment).ok().flatten()
}

/// How long after the read before it the next read of one pass starts, so that the reads of a node do not start
/// together. Each ends at its own time, so the next interval's reads are spread too.
const START_GAP: std::time::Duration = std::time::Duration::from_secs(1);

/// When the read at `index` of a pass starts, after the pass began: the first at once, each next `START_GAP` later.
fn starts_after(index: usize) -> std::time::Duration {
    START_GAP.saturating_mul(u32::try_from(index).unwrap_or(u32::MAX))
}

/// Reads every attachment that is due, each starting `START_GAP` after the one before and as many at once as the
/// runner takes, and answers how many it read.
pub async fn read_due(node: &Node, runner: &dyn PluginRunner) -> Result<usize> {
    let state = node.store().plugin_state()?;
    let due = due(node, &state);
    let reads = due.iter().enumerate().map(|(index, one)| async move {
        node.sleep(starts_after(index)).await;
        read(node, runner, one).await
    });
    let ended = futures_util::future::join_all(reads).await;
    ended.into_iter().collect::<Result<Vec<()>>>()?;
    Ok(due.len())
}

/// One read of a due attachment, to its end: the answer kept, or the failure noted and the plugin described again.
async fn read(node: &Node, runner: &dyn PluginRunner, due: &Due) -> Result<()> {
    let which = AttachmentOf::of(&due.attachment);
    let failure = match answer(node, runner, due).await {
        Ok(answer) => {
            let read_at = Timestamp::parse(&node.now_text())
                .map_err(|error| Error::internal(error.to_string()))?;
            node.store()
                .save_plugin_answer(&which, &KeptAnswer { read_at, answer })?;
            None
        }
        Err(reason) => Some(reason),
    };
    if failure.is_some_and(|reason| reason != UnreadableReason::SettingsChanged) {
        let _ = describe_again(node, runner, &due.plugin).await;
    }
    let ended = node.now();
    node.plugin_readings()
        .set(which, LastRead { ended, failure });
    Ok(())
}

/// The plugin's answer for the attachment, or why there is none. A plugin with no describe for its entry as it is now
/// is described first; settings and limits it no longer takes are `settingsChanged`, and the command is not run.
async fn answer(
    node: &Node,
    runner: &dyn PluginRunner,
    due: &Due,
) -> std::result::Result<ReadAnswer, UnreadableReason> {
    let description = match node.plugin_descriptions().of(&due.plugin) {
        Some(description) => description,
        None => describe_again(node, runner, &due.plugin).await?,
    };
    let settings = if due.plugin.keys.is_empty() {
        due.attachment.settings.clone()
    } else {
        due.plugin.settings.clone().unwrap_or_default()
    };
    fits(&description, &settings, &due.attachment.limits)
        .map_err(|_| UnreadableReason::SettingsChanged)?;
    let now = Timestamp::parse(&node.now_text()).map_err(|_| UnreadableReason::Failed)?;
    let request = ReadRequest::new(
        due.attachment.org.clone(),
        due.attachment.unit.clone(),
        settings,
        now,
    );
    runner
        .read(&due.plugin, &request)
        .await
        .map_err(|failure| failure.reason())
}

/// What the node knows of an attachment's reads: its kept answer and how its last read since the start ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub kept: Option<KeptAnswer>,
    pub last: Option<LastRead>,
}

pub fn reading(node: &Node, attachment: &AttachmentOf) -> Reading {
    Reading {
        kept: kept(node, attachment),
        last: node.plugin_readings().last(attachment),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::seconds(seconds)
    }

    fn ended(seconds: i64) -> Option<LastRead> {
        Some(LastRead {
            ended: at(seconds),
            failure: None,
        })
    }

    #[test]
    fn an_attachment_is_due_every_interval_after_its_last_read_or_its_kept_answer_and_at_once_with_neither(
    ) {
        let every = Duration::seconds(300);
        assert!(is_due(None, None, every, at(0)));
        assert!(!is_due(None, Some(at(0)), every, at(299)));
        assert!(is_due(None, Some(at(0)), every, at(300)));
        assert!(!is_due(ended(100), Some(at(0)), every, at(399)));
        assert!(is_due(ended(100), Some(at(0)), every, at(400)));
        assert!(!is_due(ended(100), None, every, at(300)));
    }
}

#[cfg(test)]
mod schedule_properties;
