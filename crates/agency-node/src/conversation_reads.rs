//! The background reads of conversations: for each team this node runs, its runtime's (`read_runtime`); for each team
//! on another node that this node's account wrote to, the account's own entries from the team's node
//! (`read_team_node`). Each team is read on its own cadence (`conversations::cadence`), one read of a team at a time, so
//! a runtime that holds its answer for a reply holds back no other team's. A read that brings a reply runs the push
//! pass at once, so that the member is told within seconds. No log line holds a message's or a reply's text.
use agency_adapters::logging::Logger;
use agency_core::conversations::{
    cadence, due_wait, is_team_node_due, read_runtime, read_team_node, tell_of_replies, Cadence,
    RuntimeRead,
};
use agency_core::Node;
use agency_proto::Id;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the node looks for a team whose read is due. Reads keep their own floor (`FLOOR_SECONDS`).
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// Where one team's reads are.
#[derive(Clone, Copy, Debug, Default)]
struct TeamReads {
    is_running: bool,
    ended: Option<Instant>,
    failures: u32,
}

type Reads = Arc<Mutex<HashMap<(Id, Id), TeamReads>>>;

/// What a due read reads.
#[derive(Clone, Copy, Debug)]
enum Source {
    /// The team's runtime, which may hold its answer this many seconds.
    Runtime(u32),
    /// The team's node, for this node's account's own entries.
    TeamNode,
}

/// Starts the reads; they run until the process ends.
pub fn start(node: Arc<Node>, logger: Logger) {
    let reads: Reads = Arc::default();
    tokio::spawn(async move {
        // What the last look said it could not do, so that a failure that goes on is said once and not at every look.
        let mut said: Option<String> = None;
        loop {
            match teams(&node) {
                Ok(all) => {
                    said = None;
                    for (org, team) in all {
                        if let Some(source) = due(&node, &reads, &org, &team) {
                            let (node, logger, reads) =
                                (node.clone(), logger.clone(), reads.clone());
                            tokio::spawn(read(node, logger, reads, org, team, source));
                        }
                    }
                }
                Err(error) => {
                    if said.as_deref() != Some(error.message.as_str()) {
                        logger.warn(
                            "conversations",
                            &format!("the conversations are not read: {error}"),
                        );
                        said = Some(error.message);
                    }
                }
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

/// The teams this node runs, and every team of the orgs this node's account is a member of: a team elsewhere is read
/// only once the account wrote to it (its cadence is `Quiet` until then).
fn teams(node: &Node) -> agency_core::Result<Vec<(Id, Id)>> {
    let account = node.account();
    let here = node
        .config()
        .teams
        .iter()
        .filter(|one| node.runs_here(&one.org, &one.team))
        .map(|one| (one.org.clone(), one.team.clone()))
        .collect::<Vec<_>>();
    let elsewhere = node
        .store()
        .read_orgs()?
        .into_iter()
        .filter(|doc| doc.body.member(&account).is_some())
        .flat_map(|doc| {
            let org = doc.body.org.clone();
            doc.body
                .teams()
                .map(|team| (org.clone(), team.id.clone()))
                .collect::<Vec<_>>()
        });
    let mut all: Vec<(Id, Id)> = here.into_iter().chain(elsewhere).collect();
    all.sort();
    all.dedup();
    Ok(all)
}

/// What a team's read reads now, if it is due: its runtime for a team this node runs, its node for one elsewhere.
fn source_for(runs_here: bool, how: Cadence, since: Option<u64>, failures: u32) -> Option<Source> {
    if runs_here {
        return due_wait(how, since, failures).map(Source::Runtime);
    }
    is_team_node_due(how, since, failures).then_some(Source::TeamNode)
}

/// What the team's due read reads, when it is due; the team is then marked as being read.
fn due(node: &Node, reads: &Reads, org: &Id, team: &Id) -> Option<Source> {
    let mut all = reads.lock().ok()?;
    let one = all
        .get(&(org.clone(), team.clone()))
        .copied()
        .unwrap_or_default();
    if one.is_running {
        return None;
    }
    // Only how often to try: a conversation that cannot be read is tried at the slowest cadence, and the read itself
    // refuses it and logs why (`conversations::keep`), where nothing is written over it.
    let records = node.store().conversation(org, team).unwrap_or_default();
    let how = cadence(&records, node.now());
    let since = one.ended.map(|ended| ended.elapsed().as_secs());
    let source = source_for(node.runs_here(org, team), how, since, one.failures)?;
    all.insert(
        (org.clone(), team.clone()),
        TeamReads {
            is_running: true,
            ..one
        },
    );
    Some(source)
}

async fn read(node: Arc<Node>, logger: Logger, reads: Reads, org: Id, team: Id, source: Source) {
    let result = match source {
        Source::Runtime(wait) => read_runtime(&node, &org, &team, wait).await,
        Source::TeamNode => read_team_node(&node, &org, &team).await,
    };
    let is_ok = result.is_ok();
    match result {
        Ok(read) => noted(&node, &logger, &org, &team, read).await,
        Err(error) => logger.warn("conversations", &format!("{org}/{team}: {}", error.message)),
    }
    if let Ok(mut all) = reads.lock() {
        let one = all
            .get(&(org.clone(), team.clone()))
            .copied()
            .unwrap_or_default();
        let failures = if is_ok { 0 } else { one.failures + 1 };
        let next = TeamReads {
            is_running: false,
            ended: Some(Instant::now()),
            failures,
        };
        all.insert((org, team), next);
    }
}

/// Logs what a read dropped, and runs the push pass when it brought a reply.
async fn noted(node: &Node, logger: &Logger, org: &Id, team: &Id, read: RuntimeRead) {
    if read.dropped > 0 {
        let dropped = read.dropped;
        logger.warn(
            "conversations",
            &format!("{org}/{team}: dropped {dropped} entries that are about no message this node handed over or sent"),
        );
    }
    if let Err(error) = tell_of_replies(node, &read).await {
        logger.warn("push", &format!("telling of a reply failed: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_team_elsewhere_is_read_from_its_node_only_once_the_account_wrote_to_it() {
        assert!(
            source_for(false, Cadence::Quiet, None, 0).is_none(),
            "no records: never read"
        );
        assert!(matches!(
            source_for(false, Cadence::Waiting, None, 0),
            Some(Source::TeamNode)
        ));
        assert!(
            source_for(false, Cadence::Waiting, Some(1), 0).is_none(),
            "the floor"
        );
        assert!(matches!(
            source_for(true, Cadence::Waiting, None, 0),
            Some(Source::Runtime(15))
        ));
        assert!(source_for(true, Cadence::Quiet, None, 0).is_none());
    }
}
