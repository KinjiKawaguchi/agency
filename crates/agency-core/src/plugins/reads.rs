//! The reads of the attachments ("When it is read, and what is kept" of "Plugins" in docs/protocol.md). The node reads
//! an attachment of a plugin that is on when it is made and then every `everySeconds`, and a failed read again no
//! sooner than that and never within 5 minutes. The floor holds however the attachment is made: a read that ran the
//! plugin's command (its describe or its read) for an org and a unit holds back the next one for 5 minutes, also when
//! the attachment was made again or taken away and made again since. Each read is a task of its own, so a slow plugin
//! delays only its own reads; an attachment is never read twice at once, and the reads of a node start at least a
//! second apart. Before a read the plugin's settings and limits are checked against its current describe: one that no
//! longer fits them is not run, and its attachment is `settingsChanged` until the owner attaches it again (or corrects
//! the entry). A read that fails describes the plugin again, unless it described it already. The last good answer of
//! each attachment is kept on disk, and a failure never replaces it, nor does the answer of a read of an attachment
//! made again or taken away while it ran; what the node knows of the reads is in memory only (`readings`), so a restart
//! reads an attachment again once its kept answer is `everySeconds` old, and one with none at once.
use super::broken;
use super::described::describe_again;
use super::readings::{BeingRead, LastRead};
use super::specs::fits;
use super::{names_unit, PluginState};
use crate::config::PluginConfig;
use crate::delivery::Period;
use crate::error::{Error, Result};
use crate::node::Node;
use crate::ports::PluginRunner;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::plugin::{
    Description, PluginAttachment, ReadAnswer, ReadRequest, UnreadableReason, MIN_EVERY_SECONDS,
};
use agency_proto::{Id, Timestamp};
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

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
    pub(super) fn of(attachment: &PluginAttachment) -> Self {
        Self {
            org: attachment.org.clone(),
            unit: attachment.unit.clone(),
            plugin: attachment.plugin.clone(),
        }
    }
}

/// The shortest wait between two reads of an attachment, failed or not: `MIN_EVERY_SECONDS`, which `PUT` checks, held
/// here too for an attachments file written by hand.
const NEVER_WITHIN: Duration = Duration::seconds(MIN_EVERY_SECONDS as i64);

/// Whether an attachment read every `every` (never under `NEVER_WITHIN`) is due at `now`: when its last read since it
/// was made ended `every` ago, or, before any since the start, when its kept answer is `every` old, and at once when it
/// has neither; and in each case never within `NEVER_WITHIN` of the end of the last read that ran the plugin for its
/// org and unit (`ran`), however it was attached since.
fn is_due(
    last: Option<LastRead>,
    ran: Option<OffsetDateTime>,
    kept_at: Option<OffsetDateTime>,
    every: Duration,
    now: OffsetDateTime,
) -> bool {
    let every = every.max(NEVER_WITHIN);
    let is_past_floor = ran.is_none_or(|ran| now >= ran + NEVER_WITHIN);
    let is_past_interval = match (last, kept_at) {
        (Some(last), _) => now >= last.ended + every,
        (None, Some(read_at)) => now >= read_at + every,
        (None, None) => true,
    };
    is_past_floor && is_past_interval
}

/// An attachment to read, with the entry of its plugin as `config.json` has it now.
struct Due {
    attachment: PluginAttachment,
    plugin: PluginConfig,
}

/// The attachments that may be read: of a plugin that is available and on, and of a unit its org's definition names.
fn readable(node: &Node, state: &PluginState) -> Vec<Due> {
    let config = node.config();
    state
        .attachments
        .iter()
        .filter(|one| state.on.contains(&one.plugin))
        // An attachment of an org whose definition cannot be read is not read: its unit is not known to be there.
        .filter(|one| {
            node.store().load_org_shared(&one.org).is_ok_and(|current| {
                current.is_some_and(|current| names_unit(&current.body, &one.unit))
            })
        })
        .filter_map(|one| {
            let plugin = config.plugin(&one.plugin)?.clone();
            Some(Due {
                attachment: one.clone(),
                plugin,
            })
        })
        .collect()
}

/// Whether an attachment is due now, from what the node knows of its reads now.
fn is_due_now(node: &Node, one: &Due) -> bool {
    let which = AttachmentOf::of(&one.attachment);
    let kept_at = kept(node, &which).and_then(|kept| clock::parse(kept.read_at.as_str()));
    let every = Duration::seconds(i64::from(one.attachment.every_seconds));
    let readings = node.plugin_readings();
    let (last, ran) = (readings.last(&which), readings.ran(&which));
    is_due(last, ran, kept_at, every, node.now())
}

/// An attachment's kept answer; one that cannot be read is none, and is written over by the next good answer.
pub(super) fn kept(node: &Node, attachment: &AttachmentOf) -> Option<KeptAnswer> {
    node.store().plugin_answer(attachment).ok().flatten()
}

/// Starts a read of every attachment that is due and is not being read: each is a task of its own for the caller to
/// run, so that a read that waits for a slow plugin holds back no other. The first starts at once and each next
/// `START_GAP` after the one before, also across calls.
pub fn start_due(
    node: &Arc<Node>,
    runner: &Arc<dyn PluginRunner>,
) -> Result<Vec<BoxFuture<'static, Result<()>>>> {
    let state = node.store().plugin_state()?;
    let started = readable(node, &state)
        .into_iter()
        .filter_map(|one| {
            let held = BeingRead::take(node, AttachmentOf::of(&one.attachment))?;
            // Decided only once the attachment is held: a read of it that ended before has noted its end by then, and
            // none can end meanwhile.
            is_due_now(node, &one).then(|| started(node, runner, one, held))
        })
        .collect();
    Ok(started)
}

/// The task of one read: it waits for its start, reads, and then lets the attachment go.
fn started(
    node: &Arc<Node>,
    runner: &Arc<dyn PluginRunner>,
    due: Due,
    held: BeingRead,
) -> BoxFuture<'static, Result<()>> {
    let now = node.now();
    let wait = std::time::Duration::try_from(node.plugin_readings().start_at(now) - now)
        .unwrap_or_default();
    let (node, runner) = (Arc::clone(node), Arc::clone(runner));
    Box::pin(async move {
        let _held = held;
        node.sleep(wait).await;
        read(&node, runner.as_ref(), &due).await
    })
}

/// Starts the reads that are due as `start_due` does, waits for them to end, and answers how many it started.
pub async fn read_due(node: &Arc<Node>, runner: &Arc<dyn PluginRunner>) -> Result<usize> {
    let started = start_due(node, runner)?;
    let count = started.len();
    futures_util::future::join_all(started)
        .await
        .into_iter()
        .collect::<Result<Vec<()>>>()?;
    Ok(count)
}

/// How a read went: the plugin's answer or why there is none, whether the read described the plugin, and whether it ran
/// the plugin's command at all (a `describe` or a `read`).
struct Outcome {
    answer: std::result::Result<ReadAnswer, UnreadableReason>,
    has_described: bool,
    has_run: bool,
}

/// One read of a due attachment, to its end: the plugin described again after a failure, unless this read described
/// it already, and then what is kept of the read.
async fn read(node: &Node, runner: &dyn PluginRunner, due: &Due) -> Result<()> {
    let outcome = answer(node, runner, due).await;
    let has_failed = outcome
        .answer
        .as_ref()
        .is_err_and(|reason| *reason != UnreadableReason::SettingsChanged);
    if has_failed && !outcome.has_described {
        let _ = describe_again(node, runner, &due.plugin).await;
    }
    let kept = keep_ended(node, due, outcome).await?;
    super::rule_requests::act(node).await?;
    // After the rules, so that numbers that cannot be entered never hold up what a broken rule does. Outside the write
    // lock, which each number takes for itself.
    if let Some(kept) = kept {
        let earlier = kept.earlier.as_ref().map(|one| &one.answer);
        super::kpi_sources::enter(node, &due.attachment, earlier, &kept.latest).await?;
    }
    Ok(())
}

/// A good answer as it was kept, with the one it took the place of.
struct Replaced {
    earlier: Option<KeptAnswer>,
    latest: ReadAnswer,
}

/// Notes that the plugin ran, whatever follows, and then, if the attachment is still the one that was read, how the
/// read ended and its answer when it is a good one. When it was made again with other settings or taken away meanwhile,
/// only that the plugin ran is noted. What could not be kept is the error, after the notes.
async fn keep_ended(node: &Node, due: &Due, outcome: Outcome) -> Result<Option<Replaced>> {
    let which = AttachmentOf::of(&due.attachment);
    let _guard = node.write_lock().lock().await;
    let ended = node.now();
    let readings = node.plugin_readings();
    if outcome.has_run {
        readings.ran_at(&which, ended);
    }
    let state = node.store().plugin_state()?;
    if !state.attachments.contains(&due.attachment) {
        return Ok(None);
    }
    let failure = outcome.answer.as_ref().err().copied();
    readings.ended(&which, LastRead { ended, failure });
    let Ok(answer) = outcome.answer else {
        return Ok(None);
    };
    let read_at =
        Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.to_string()))?;
    let earlier = self::kept(node, &which);
    let kept = KeptAnswer { read_at, answer };
    node.store().save_plugin_answer(&which, &kept)?;
    let rules = node
        .plugin_descriptions()
        .of(&due.plugin)
        .map(|described| described.rules)
        .unwrap_or_default();
    broken::follow(node, &state)?;
    broken::observe(node, &due.attachment, &rules, &kept.answer)?;
    Ok(Some(Replaced {
        earlier,
        latest: kept.answer,
    }))
}

/// The plugin's answer for the attachment, or why there is none. A plugin with no describe for its entry as it is now
/// is described first; settings and limits it no longer takes are `settingsChanged`, and the command is not run.
async fn answer(node: &Node, runner: &dyn PluginRunner, due: &Due) -> Outcome {
    let (description, has_described) = match node.plugin_descriptions().of(&due.plugin) {
        Some(description) => (Ok(description), false),
        None => (describe_again(node, runner, &due.plugin).await, true),
    };
    let request = description.and_then(|description| request_for(node, due, &description));
    let answer = match &request {
        Ok(request) => runner
            .read(&due.plugin, request)
            .await
            .map_err(|failure| failure.reason()),
        Err(reason) => Err(*reason),
    };
    Outcome {
        answer,
        has_described,
        has_run: has_described || request.is_ok(),
    }
}

/// The request of a read, or `settingsChanged` when the plugin's describe no longer takes the attachment's settings and
/// limits.
fn request_for(
    node: &Node,
    due: &Due,
    description: &Description,
) -> std::result::Result<ReadRequest, UnreadableReason> {
    let settings = if due.plugin.keys.is_empty() {
        due.attachment.settings.clone()
    } else {
        due.plugin.settings.clone().unwrap_or_default()
    };
    fits(description, &settings, &due.attachment.limits)
        .map_err(|_| UnreadableReason::SettingsChanged)?;
    let now = Timestamp::parse(&node.now_text()).map_err(|_| UnreadableReason::Failed)?;
    let today = Period::new(node.now(), node.utc_offset(), 1).last();
    let request = ReadRequest::new(
        due.attachment.org.clone(),
        due.attachment.unit.clone(),
        settings,
        now,
    );
    Ok(request.with_today(today))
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
        assert!(is_due(None, None, None, every, at(0)));
        assert!(!is_due(None, None, Some(at(0)), every, at(299)));
        assert!(is_due(None, None, Some(at(0)), every, at(300)));
        assert!(!is_due(ended(100), None, Some(at(0)), every, at(399)));
        assert!(is_due(ended(100), None, Some(at(0)), every, at(400)));
        assert!(!is_due(ended(100), None, None, every, at(300)));
    }

    #[test]
    fn an_attachment_made_again_waits_five_minutes_from_the_last_read_that_ran_its_plugin() {
        let every = Duration::seconds(3600);
        assert!(!is_due(None, Some(at(100)), None, every, at(399)));
        assert!(is_due(None, Some(at(100)), None, every, at(400)));
        assert!(!is_due(ended(100), Some(at(100)), None, every, at(400)));
    }
}

#[cfg(test)]
mod schedule_properties;
