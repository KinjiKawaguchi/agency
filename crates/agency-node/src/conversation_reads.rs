//! The background reads of the conversations of the teams this node runs: each team on its own cadence
//! (`conversations::cadence` and `due_wait`), one read of a team at a time, so a runtime that holds its answer for a
//! reply holds back no other team's. No log line holds a message's or a reply's text.
use agency_adapters::logging::Logger;
use agency_core::conversations::{cadence, due_wait, read_runtime, RuntimeRead};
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

/// Starts the reads; they run until the process ends.
pub fn start(node: Arc<Node>, logger: Logger) {
    let reads: Reads = Arc::default();
    tokio::spawn(async move {
        loop {
            for (org, team) in teams(&node) {
                if let Some(wait) = due(&node, &reads, &org, &team) {
                    tokio::spawn(read(
                        node.clone(),
                        logger.clone(),
                        reads.clone(),
                        org,
                        team,
                        wait,
                    ));
                }
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

fn teams(node: &Node) -> Vec<(Id, Id)> {
    node.config()
        .teams
        .iter()
        .filter(|one| node.runs_here(&one.org, &one.team))
        .map(|one| (one.org.clone(), one.team.clone()))
        .collect()
}

/// How long the runtime may hold its answer, when the team is due; the team is then marked as being read.
fn due(node: &Node, reads: &Reads, org: &Id, team: &Id) -> Option<u32> {
    let mut all = reads.lock().ok()?;
    let one = all
        .get(&(org.clone(), team.clone()))
        .copied()
        .unwrap_or_default();
    if one.is_running {
        return None;
    }
    let how = cadence(&node.store().conversation(org, team), node.now());
    let since = one.ended.map(|ended| ended.elapsed().as_secs());
    let wait = due_wait(how, since, one.failures)?;
    all.insert(
        (org.clone(), team.clone()),
        TeamReads {
            is_running: true,
            ..one
        },
    );
    Some(wait)
}

async fn read(node: Arc<Node>, logger: Logger, reads: Reads, org: Id, team: Id, wait: u32) {
    let result = read_runtime(&node, &org, &team, wait).await;
    let is_ok = result.is_ok();
    match result {
        Ok(RuntimeRead { dropped, .. }) if dropped > 0 => logger.warn(
            "conversations",
            &format!("{org}/{team}: dropped {dropped} entries of the runtime's that this node did not hand over"),
        ),
        Ok(_) => {}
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
