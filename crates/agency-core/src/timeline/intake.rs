//! Taking the changes an agent's harness sends, and dropping what is no longer kept (docs/protocol.md,
//! "Timeline"). The team runs here and has the agent, the agent is within its rate, and no log line or error holds
//! what was sent.
use crate::agent_tools::{agent_of, team_of_agent, By};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::timeline::TimelineBatch;
use agency_proto::Id;

/// The most batches of one agent a node takes in a minute.
pub const BATCHES_A_MINUTE: usize = 60;
pub use agency_proto::timeline::AGENTS;

/// Keeps what `batch` says of the agent `name` of the team.
pub async fn send(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    batch: TimelineBatch,
) -> Result<()> {
    team_of_agent(node, org, team, name, by)?;
    batch.check().map_err(Error::bad_request)?;
    if !node.take_timeline_batch(org, team, name, BATCHES_A_MINUTE) {
        return Err(Error::new(
            ErrorKind::TooMany,
            format!("more than {BATCHES_A_MINUTE} batches of an agent in a minute"),
        ));
    }
    check_has_agent(node, org, team, name, by).await?;
    let _guard = node.write_lock().lock().await;
    let store = node.store();
    let kept = store.timeline(org, team, name)?;
    if kept.is_none() && store.timeline_count(org, team)? >= AGENTS {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the node keeps timelines of {AGENTS} agents of a team at most"),
        ));
    }
    let kept = kept.unwrap_or_default();
    let is_begun = !kept.has_session(&batch.session);
    let record = kept.receive(&batch, node.now(), crate::secrets::looks_secret);
    if is_begun && record.has_session(&batch.session) {
        node.last_views()
            .note_session(org, team, name, || node.now());
    }
    store.save_timeline(org, team, name, &record)
}

/// Refuses a name the team's runtime does not have, as the agent's other tools do. While the team's view cannot be
/// read, a name the node already keeps a timeline of is taken: the view had it when the node began to.
async fn check_has_agent(node: &Node, org: &Id, team: &Id, name: &str, by: &By) -> Result<()> {
    match agent_of(node, org, team, name, by).await {
        Ok(_) => Ok(()),
        Err(error)
            if error.kind == ErrorKind::Unavailable
                && node.store().timeline(org, team, name)?.is_some() =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Compacts every timeline kept, and removes those that hold nothing any more, whose agent sent nothing for long, or
/// whose team does not run here. What cannot be swept stops nothing else and is told of at the end.
pub async fn sweep(node: &Node) -> Result<()> {
    let store = node.store();
    let listed = store.timeline_teams()?;
    let mut failed = listed.unreadable;
    for (org, team) in listed.teams {
        match store.timeline_agents(&org, &team) {
            Ok(found) => {
                failed.extend(found.unreadable);
                for name in found.names {
                    if let Err(error) = sweep_one(node, &org, &team, &name).await {
                        failed.push(error.message);
                    }
                }
            }
            Err(error) => failed.push(error.message),
        }
    }
    match failed.first() {
        None => Ok(()),
        Some(first) => Err(Error::internal(format!(
            "{} of the timelines could not be swept, the first: {first}",
            failed.len()
        ))),
    }
}

async fn sweep_one(node: &Node, org: &Id, team: &Id, name: &str) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let store = node.store();
    let Some(record) = store.timeline(org, team, name)? else {
        return Ok(());
    };
    let now = node.now();
    let kept = record.clone().compact(now);
    let is_hosted = node.hosted(org, team).is_some();
    if !is_hosted || kept.is_abandoned(now) || kept.holds_nothing(now) {
        store.remove_timeline(org, team, name)
    } else if kept != record {
        store.save_timeline(org, team, name, &kept)
    } else {
        Ok(())
    }
}
