//! What a running node does on its own, on schedules that never wait for one another: re-reading what other
//! nodes hold (replicas, peers, definitions, held joins), telling the owner and guests what is new (push),
//! delivering the outbox, and reading the conversations of the teams it runs (`conversation_reads`). A team node
//! that does not answer slows only the first: notifications and queued decisions keep their pace.
use agency_adapters::logging::Logger;
use agency_adapters::system::OutboxWake;
use agency_core::invites::finish_joins;
use agency_core::outbox::deliver_due;
use agency_core::push::notify_waiting;
use agency_core::ships::record_all;
use agency_core::views::refresh;
use agency_core::Node;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

/// How often each kind of work runs. The pause is counted from the end of a run, so a slow run never overlaps
/// the next one of its own kind; except the outbox's, which is the longest it waits for its bell before it starts a
/// pass, while an earlier pass may still be delivering (see `start`).
#[derive(Clone, Copy, Debug)]
pub struct Schedule {
    pub replicas: Duration,
    pub push: Duration,
    pub outbox: Duration,
    /// How often the agent messages still queued are looked at, to be told again when their wait is over
    /// (agency#1373): each lives an hour.
    pub agent_messages: Duration,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            replicas: Duration::from_secs(30),
            push: Duration::from_secs(30),
            outbox: Duration::from_secs(2),
            agent_messages: Duration::from_secs(30),
        }
    }
}

/// How often the decision record is pruned, after the pass at the start.
const AUDIT_PRUNE_EVERY: Duration = Duration::from_secs(24 * 3600);

/// How often the refused parcels that have been kept long enough are deleted, after the pass at the start.
const REFUSED_PRUNE_EVERY: Duration = Duration::from_secs(24 * 3600);

/// Starts the schedules; each runs until the process ends. The outbox also runs as soon as a parcel is queued:
/// the node rings its bell (`OutboxWake`), so a decision a client sent goes out at once, and `schedule.outbox` is only
/// how long it waits at most to look for parcels whose retry is due. Each pass of the outbox is a task of its own and
/// is not waited for: a pass that waits on a team's runtime or a node that does not answer holds that lane only
/// (`deliver_due` leaves it to that pass), and the next pass delivers the others.
pub fn start(node: Arc<Node>, logger: Logger, schedule: Schedule) {
    let wake = Arc::new(OutboxWake::default());
    node.set_outbox_bell(wake.clone());
    every(schedule.replicas, node.clone(), logger.clone(), replicas);
    every(schedule.push, node.clone(), logger.clone(), push);
    every(AUDIT_PRUNE_EVERY, node.clone(), logger.clone(), prune_audit);
    every(
        REFUSED_PRUNE_EVERY,
        node.clone(),
        logger.clone(),
        prune_refused,
    );
    every(
        schedule.agent_messages,
        node.clone(),
        logger.clone(),
        retell,
    );
    crate::conversation_reads::start(node.clone(), logger.clone());
    tokio::spawn(async move {
        loop {
            tokio::spawn(outbox(node.clone(), logger.clone()));
            wake.wait(schedule.outbox).await;
        }
    });
}

fn every<F, Fut>(pause: Duration, node: Arc<Node>, logger: Logger, work: F)
where
    F: Fn(Arc<Node>, Logger) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        loop {
            work(node.clone(), logger.clone()).await;
            tokio::time::sleep(pause).await;
        }
    });
}

async fn replicas(node: Arc<Node>, logger: Logger) {
    // Expired held changes are dropped, and a held join's invite freed, even when nobody looks.
    // A signing that stopped between its published version and the claim's mark is finished here, whoever confirmed.
    match agency_core::claims::mark_hosted_claims(&node).await {
        Ok(marked) => {
            for (org, seat) in marked {
                logger.warn(
                    "claims",
                    &format!("marked the claim of seat {seat} in {org} confirmed: its member was already published"),
                );
            }
        }
        Err(error) => logger.warn("claims", &format!("marking claims failed: {error}")),
    }
    if let Err(error) = agency_core::pending_root::waiting(&node) {
        logger.warn("root", &format!("sweeping held changes failed: {error}"));
    }
    if let Err(error) = finish_joins(&node).await {
        logger.warn("joins", &format!("asking for held joins failed: {error}"));
    }
    if let Err(error) = refresh(&node).await {
        logger.warn(
            "replicas",
            &format!("re-reading the replicas failed: {error}"),
        );
    }
    if let Err(error) = record_all(&node).await {
        logger.warn(
            "ships",
            &format!("remembering the days epics shipped failed: {error}"),
        );
    }
}

async fn push(node: Arc<Node>, logger: Logger) {
    match notify_waiting(&node).await {
        Ok(pass) => {
            for recovery in pass.recoveries {
                logger.warn("recovery", &recovery);
                eprintln!("agency: {recovery}");
            }
            for failure in pass.failures {
                logger.warn(
                    "push",
                    &format!("a push notification was not sent: {failure}"),
                );
            }
        }
        Err(error) => logger.warn(
            "requests",
            &format!("checking for new requests failed: {error}"),
        ),
    }
}

async fn outbox(node: Arc<Node>, logger: Logger) {
    if let Err(error) = deliver_due(&node).await {
        logger.warn("outbox", &format!("retrying the outbox failed: {error}"));
    }
}

async fn retell(node: Arc<Node>, logger: Logger) {
    if let Err(error) = agency_core::agent_messages::retell_due(&node).await {
        logger.warn(
            "agent-messages",
            &format!("telling queued agent messages again failed: {error}"),
        );
    }
}

/// Deletes the refused parcels that were refused more than `REFUSED_KEEP_DAYS` days ago. It runs when the node starts and
/// once a day, so the text of a decision that was refused does not stay on the disk for ever.
pub async fn prune_refused(node: Arc<Node>, logger: Logger) {
    if let Err(error) = agency_core::outbox::prune_refused_parcels(&node) {
        logger.warn(
            "outbox",
            &format!("deleting the old refused parcels failed: {error}"),
        );
    }
}

/// Deletes the days of the decision record that are older than `audit.keepDays`, for every team on the disk. It
/// runs when the node starts and once a day, so a team that gets no new decision, or that the node no longer
/// runs, does not keep its lines for ever.
pub async fn prune_audit(node: Arc<Node>, logger: Logger) {
    if let Err(error) = agency_core::applied_decisions::prune_applied_decisions(&node) {
        logger.warn(
            "audit",
            &format!("dropping the old days of the decision record failed: {error}"),
        );
    }
}
